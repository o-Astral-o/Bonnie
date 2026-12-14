//! The backend tessera-app drives: it asks for rows, searches, sorts, previews and exports, and
//! hands us the files or game the user picked.
//!
//! As shipped, loading lists every file under the chosen paths as a raw asset, preview shows its
//! bytes, and export copies it out. Replace the three `TODO` points with the game's own formats.

use std::ops::Index;
use flate2::read::ZlibDecoder;
use porter_texture::Image;
use crate::asset::CompressionMethod;
use crate::assets::drawable::{translate_drawable, DRAWABLE_DEFINITION};
use crate::assets::drawable_dict::{translate_drawable_dict, DRAWABLE_DICT_DEFINITION};
use crate::assets::image::translate_image;
use crate::prelude::*;
use crate::packages::rpf::rpf_support::load_rpf;
use crate::prelude::ttpf_support::load_ttpf;
use crate::session::pull_image;

pub struct AssetManager {
    /// Everything loaded, in load order.
    assets: RwLock<Vec<Asset>>,
    /// Row index to asset index, after search, column filters and sort.
    visible: RwLock<Vec<usize>>,
    search: RwLock<Option<SearchTerm>>,
    filters: RwLock<AssetColumnFilters>,
    export_cancel: AtomicCancel,
    export_progress: AtomicProgress,
}

impl AssetManager {
    pub fn new() -> Self {
        Self {
            assets: RwLock::new(Vec::new()),
            visible: RwLock::new(Vec::new()),
            search: RwLock::new(None),
            filters: RwLock::new(AssetColumnFilters::default()),
            export_cancel: AtomicCancel::new(),
            export_progress: AtomicProgress::new(),
        }
    }

    /// The asset behind a visible row.
    fn asset_at<'a>(&self, assets: &'a [Asset], row: usize) -> Option<&'a Asset> {
        let visible = self.visible.read().ok()?;
        assets.get(*visible.get(row)?)
    }

    /// Recomputes the visible rows from the current search and column filters.
    fn refresh_visible(&self) {
        let assets = self.assets.read().unwrap();
        let search = self.search.read().unwrap();
        let filters = self.filters.read().unwrap();

        let rows: Vec<usize> = assets
            .as_slice()
            .into_par_iter()
            .enumerate()
            .filter(|(_, asset)| {
                let searched = search
                    .as_ref()
                    .is_none_or(|term| term.matches(asset.search_asset()));
                let typed = filters
                    .types
                    .as_ref()
                    .is_none_or(|types| types.contains(asset.kind.type_name()));
                let status = filters
                    .statuses
                    .as_ref()
                    .is_none_or(|statuses| statuses.contains(&asset.status.to_string()));
                searched && typed && status
            })
            .map(|(index, _)| index)
            .collect();

        *self.visible.write().unwrap() = rows;
    }

    /// TODO: open the game's containers and list their assets. This lists plain files.
    fn load_paths(&self, paths: &[PathBuf]) -> BonnieResult<Vec<Asset>> {
        let mut files = Vec::new();
        for path in paths {
            collect_files(path, &mut files)?;
        }

        let assets = files
            .into_par_iter()
            .map(|path| -> BonnieResult<Vec<Asset>> {
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();

                match ext.as_str() {
                    "rpf" => Ok(load_rpf(&path)?),
                    "ttpf" => Ok(load_ttpf(&path)?),
                    _ => Ok(vec![]),
                }
            })
            .collect::<BonnieResult<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect();

        Ok(assets)
    }

    /// TODO: decode the asset for the preview pane. This shows the raw bytes.
    fn preview_asset(&self, asset: &Asset, _settings: &Settings) -> BonnieResult<AssetPreview> {
        let preview = match &asset.kind {
            AssetKind::Drawable(_) => {
                let mut reader = asset.location.create_reader()?;
                let virt = asset.location.virtual_size.unwrap();
                let (name, model) = translate_drawable(&mut reader, virt, 0)?;
                AssetPreview::Model(name, model, vec![])
            }
            AssetKind::DrawableDict(_) => {
                let mut previews: Vec<AssetPreview> = vec![];
                for (name, model) in translate_drawable_dict(asset)? {
                    // Load model images
                    let mut images: Vec<Option<Image>> = vec![];
                    for mat in &model.materials {
                        for image in &mat.textures {
                            let index = pull_image(image.hash);
                            
                            if let Some(index) = index {
                                let ass = &self.assets.read().unwrap()[index];
                                images.push(Some(translate_image(ass)?));
                            }
                            else { 
                                images.push(None);
                                continue;
                            }
                        }
                    }

                    previews.push(AssetPreview::Model(name.clone(), model.clone(), images))
                }
                AssetPreview::List(previews)
            }
            AssetKind::Image(_) => {
                AssetPreview::Image(asset.name.clone(), translate_image(asset)?)
            }
            _ => {
                AssetPreview::RawFile(asset.name.clone(), read_location(&asset.location)?)
            }
        };

        Ok(preview)
    }

    fn export_asset(&self, asset: &Asset, settings: &Settings) -> BonnieResult<()> {
        // TODO: Per-game export paths
        let asset_root = settings.output_directory().join("GTA VI");
        let definition = definition_for(&asset.kind)
            .ok_or_else(|| BonnieError::unsupported("No exporter for this asset kind yet"))?;
        let destination = asset.prepare_export_destination(&asset_root)?;
        (definition.export)(asset, settings, &destination)
    }
}

/// Every file under `path`, or `path` itself when it is a file.
fn collect_files(path: &Path, output: &mut Vec<PathBuf>) -> BonnieResult<()> {
    if path.is_file() {
        output.push(path.to_path_buf());
        return Ok(());
    }

    for entry in fs::read_dir(path)? {
        collect_files(&entry?.path(), output)?;
    }

    Ok(())
}

/// The bytes an asset's location points at.
fn read_location(location: &Location) -> BonnieResult<Vec<u8>> {
    let mut file = File::open(&location.path)?;

    let Some(chunks) = &location.chunks else {
        return Ok(file.read_array_at::<u8>(location.offset, location.size as usize)?);
    };

    let mut out = Vec::with_capacity(location.decompressed_size.unwrap_or(0) as usize);
    for chunk in chunks {
        let raw = file.read_array_at::<u8>(location.offset + chunk.offset, chunk.size as usize)?;
        match chunk.compression {
            CompressionMethod::ZLib => { ZlibDecoder::new(raw.as_slice()).read_to_end(&mut out)?; }
            CompressionMethod::None => out.extend_from_slice(&raw),
        }
    }
    Ok(out)
}

pub struct AssetDefinition {
    pub export: fn(&Asset, &Settings, &Path) -> BonnieResult<()>,
}
static RAW_DEFINITION: AssetDefinition = AssetDefinition {
    export: write_raw
};

fn definition_for(kind: &AssetKind) -> Option<&'static AssetDefinition> {
    match kind {
        AssetKind::Drawable(_) => Some(&DRAWABLE_DEFINITION),
        AssetKind::DrawableDict(_) => Some(&DRAWABLE_DICT_DEFINITION),
        _ => Some(&RAW_DEFINITION),
    }
}

pub fn write_raw(asset: &Asset, settings: &Settings, destination: &Path) -> BonnieResult<()> {
    if settings.skip_previously_exported() && destination.is_file() {
        return Ok(());
    }
    fs::write(destination, read_location(&asset.location)?)?;
    Ok(())
}

pub fn write_model(model: &Model, settings: &Settings, destination: &Path) -> BonnieResult<()> {
    // Write each format from user settings
    let formats = settings.model_file_types();
    for format in formats {
        model.save(destination, format)?;
    }
    Ok(())
}

impl tessera_app::AssetManager for AssetManager {
    fn supports_files(&self) -> bool {
        true
    }

    fn supports_games(&self) -> bool {
        false
    }

    /// Pick a folder rather than files; the game's whole install is usually the unit of work.
    fn loads_folders(&self) -> bool {
        true
    }

    fn display_icon(&self) -> Option<Icon> {
        let path = std::env::current_exe().ok()?;
        Icon::extract(path)
    }

    fn assets_info(&self, row: usize) -> Vec<(String, Option<Color>)> {
        let assets = self.assets.read().unwrap();

        match self.asset_at(&assets, row) {
            Some(asset) => vec![
                (asset.name.clone(), None),
                (asset.kind.type_name().to_string(), Some(asset.kind.color())),
                (asset.status.to_string(), Some(asset.status.color())),
                (asset.info(), None),
            ],
            None => Vec::new(),
        }
    }

    fn assets_visible(&self) -> usize {
        self.visible.read().unwrap().len()
    }

    fn assets_total(&self) -> usize {
        self.assets.read().unwrap().len()
    }

    fn search(&self, term: Option<SearchTerm>) {
        *self.search.write().unwrap() = term;
        self.refresh_visible();
    }

    fn set_column_filters(&self, filters: AssetColumnFilters) {
        *self.filters.write().unwrap() = filters;
        self.refresh_visible();
    }

    fn sort(&self, column: Option<usize>, statuses: Vec<ColumnStatus>) -> Vec<ColumnStatus> {
        let mut statuses = statuses;

        let Some(column) = column else {
            return statuses;
        };

        let sort = match statuses[column].sort {
            Sort::None | Sort::Descending => Sort::Ascending,
            Sort::Ascending => Sort::Descending,
        };

        for (index, status) in statuses.iter_mut().enumerate() {
            status.sort = if index == column { sort } else { Sort::None };
        }

        let assets = self.assets.read().unwrap();
        let mut visible = self.visible.write().unwrap();

        visible.sort_by(|a, b| {
            let order = assets[*a].compare(&assets[*b], column);
            match sort {
                Sort::Descending => order.reverse(),
                _ => order,
            }
        });

        statuses
    }

    fn load_files(&self, _settings: Settings, files: Vec<PathBuf>) -> Result<(), String> {
        if files.is_empty() {
            return Err("No files were selected.".to_string());
        }

        let mut assets = self.load_paths(&files).map_err(|error| error.to_string())?;
        self.assets.write().unwrap().append(&mut assets);
        self.refresh_visible();

        Ok(())
    }

    fn preview(
        &self,
        settings: Settings,
        controller: Controller,
        row: usize,
        raw: bool,
        request_id: u64,
    ) {
        let assets = self.assets.read().unwrap();

        let Some(asset) = self.asset_at(&assets, row) else {
            return controller.preview_update(request_id, AssetPreview::PreviewError);
        };

        let preview = if raw {
            read_location(&asset.location).map(|bytes| AssetPreview::RawFile(asset.name.clone(), bytes))
        } else {
            self.preview_asset(asset, &settings)
        };

        match preview {
            Ok(preview) => controller.preview_update(request_id, preview),
            Err(BonnieError::Unsupported(_)) => {
                controller.preview_update(request_id, AssetPreview::NotSupported)
            }
            Err(_) => controller.preview_update(request_id, AssetPreview::PreviewError),
        }
    }

    fn export(&self, settings: Settings, controller: Controller, rows: Vec<usize>) {
        self.export_progress.reset(rows.len());
        self.export_cancel.reset();

        let assets = self.assets.read().unwrap();
        let semaphore = AtomicSemaphore::new();

        porter_threads::scope(|scope| {
            for row in rows {
                if self.export_cancel.is_cancelled() {
                    break;
                }

                let Some(asset) = self.asset_at(&assets, row) else {
                    self.export_progress.increment();
                    continue;
                };

                let lock = semaphore.wait();
                let controller = controller.clone();
                let settings = settings.clone();

                scope.spawn(move |_| {
                    if asset.status.is_available() {
                        asset.status.set(AssetStatus::EXPORTING);
                        controller.progress_update(self.export_progress.value());

                        let status = match self.export_asset(asset, &settings) {
                            Ok(()) => AssetStatus::EXPORTED,
                            Err(BonnieError::Unsupported(_)) => AssetStatus::NOT_SUPPORTED,
                            Err(_) => AssetStatus::ERROR,
                        };
                        asset.status.set(status);
                    }

                    self.export_progress.increment();
                    controller.progress_update(self.export_progress.value());
                    drop(lock);
                });
            }
        });

        controller.progress_finish();
    }

    fn export_cancel(&self) {
        self.export_cancel.signal();
    }
}

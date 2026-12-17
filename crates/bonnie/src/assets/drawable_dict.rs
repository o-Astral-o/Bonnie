use std::collections::HashMap;
use std::fs;
use std::fs::{File};
use std::io::Cursor;
use std::path::Path;
use porter_model::Model;
use tessera_app::{AssetStatus, Settings};
use crate::asset::{Asset, Location, NameHash};
use crate::asset::AssetKind::DrawableDict;
use crate::asset_manager::{write_model, AssetDefinition};
use crate::assets::drawable::translate_drawable;
use crate::assets::resource::{resolve_offset, PgArray};
use crate::name_db_manager::NameDBPackageType;
use crate::prelude::BonnieResult;
use crate::prelude::rpf9_support::{read_head, TOCEntry};
use crate::prelude::SeekReadExt;

#[derive(Debug, Default)]
pub struct DrawableDictAsset {
    pub drawable_count: u32,
}

pub static DRAWABLE_DICT_DEFINITION: AssetDefinition = AssetDefinition {
    export: export_drawable_dict,
};

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct DrawableDictionary {
    pub vtable: u64,
    pub page_map: u64,
    pub parent: u64,
    pub ref_count: u32,
    pad: u32,
    pub keys: PgArray,
    pub drawables: PgArray,
}

// Create DrawableDict asset from a TOC entry.
pub fn drawable_dict_asset(file: &mut File, path: &Path, entry: &mut TOCEntry) -> BonnieResult<Asset> {
    let mut reader: Cursor<Vec<u8>> = Cursor::new(read_head(file, entry.file_offset.unwrap(), entry)?);
    let dict = reader.read_struct_at::<DrawableDictionary>(0)?;

    Ok(Asset {
        name: NameHash::new(
            "DrawableDict",
            entry.name_hash.unwrap(),
            NameDBPackageType::RAGE9
        ),
        status: AssetStatus::LOADED,
        location: Location {
            path: path.to_path_buf(),
            offset: entry.file_offset.unwrap(),
            size: entry.stored_size.unwrap(),
            decompressed_size: entry.uncompressed_size,
            chunks: entry.chunks.clone(),
            virtual_size: entry.virtual_size
        },
        kind: DrawableDict(
            DrawableDictAsset {
                drawable_count: dict.drawables.count as u32
            }
        ),
    })
}

// Translate a DrawableDict asset into porter-lib Models.
// pub fn translate_drawable_dict(asset: &Asset) -> BonnieResult<HashMap<String, Model>> {
pub fn translate_drawable_dict(reader: &mut Cursor<Vec<u8>>, virt: u64) -> BonnieResult<HashMap<String, Model>> {
    let mut result: HashMap<String, Model> = HashMap::new();

    let dict = reader.read_struct_at::<DrawableDictionary>(0)?;

    let ptrs_pos = resolve_offset(reader, virt, dict.drawables.elements)?;
    for ptr in reader.read_array_at::<u64>(ptrs_pos, dict.drawables.count as usize)? {
        let offset = resolve_offset(reader, virt, ptr)?;

        // Translate Drawable into porter-lib Model & push
        let (child_name, model) = translate_drawable(reader, virt, offset)?;
        result.insert(child_name, model);
    }

    Ok(result)
}
// Export a DrawableDict asset as porter-lib Models
pub fn export_drawable_dict(asset: &Asset, settings: &Settings, destination: &Path) -> BonnieResult<()> {
    // Prepare export destination
    let destination = destination.join(&asset.name.string);
    fs::create_dir_all(&destination)?;

    // Translate into porter-lib Models
    let virt = asset.location.virtual_size.unwrap();
    let mut reader = Cursor::new(asset.location.read_location(false)?);
    for (name, model) in translate_drawable_dict(&mut reader, virt)? {
        // Save
        write_model(&model, settings, &destination.join(name))?;
    }

    Ok(())
}
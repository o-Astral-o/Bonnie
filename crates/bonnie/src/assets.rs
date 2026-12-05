//! What the asset table shows: one [`Asset`] per row, with the per-kind details the Info column
//! and search read.

use porter_utils::AsHumanBytes;

use crate::prelude::*;

/// Where an asset's bytes come from. Replace with the game's own location (archive + offset,
/// chunk id, memory address, ...).
#[derive(Debug, Clone)]
pub struct Location {
    pub path: PathBuf,
    pub offset: u64,
    pub size: u64,
    pub decompressed_size: Option<u64>,
    pub chunks: Option<Vec<Chunk>>,
}

#[derive(Debug)]
pub struct Asset {
    pub name: String,
    pub status: AssetStatus,
    pub location: Location,
    pub kind: AssetKind,
}

/// Per-kind metadata, listed in the order the Type column sorts and filters them.
#[derive(Debug)]
pub enum AssetKind {
    Model(ModelAsset),
    Image(ImageAsset),
    Animation(AnimationAsset),
    Material(MaterialAsset),
    Sound(SoundAsset),
    RawFile(RawFileAsset),
    Video(VideoAsset),
}

// RPF asset types TODO: Replace AssketKind with this and create `..Asset` structs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetType {
    #[default]
    Unknown,
    // ResourceEntry
    Drawable, Fragment, DrawableDict, TextureDict, Bounds, BVH,
    ClipDict, ParticleFX, MapData, MapTypes, CutsceneAnim, Navmesh,
    AnimScene, SecondaryMotion, Script, Gestures, TextTable,
    // BinaryEntry
    Archive, XML, RBF, ShaderCache, PSO, GFX, DDS, PNG, MoveNetwork, PAMH, AWC, Bink,
}
impl AssetType {
    
}

impl AssetKind {
    /// The label of each kind, indexed by [`AssetKind::index`]; a new kind goes in both.
    pub const TYPE_NAMES: &'static [&'static str] =
        &["Model", "Image", "Animation", "Material", "Sound", "RawFile", "Video"];

    pub fn index(&self) -> usize {
        match self {
            AssetKind::Model(_) => 0,
            AssetKind::Image(_) => 1,
            AssetKind::Animation(_) => 2,
            AssetKind::Material(_) => 3,
            AssetKind::Sound(_) => 4,
            AssetKind::RawFile(_) => 5,
            AssetKind::Video(_) => 6,
        }
    }

    pub fn type_name(&self) -> &'static str {
        Self::TYPE_NAMES[self.index()]
    }

    /// The colour the Type column tints this kind with.
    pub fn color(&self) -> Color {
        match self {
            AssetKind::Model(_) => ASSET_TYPE_MODEL,
            AssetKind::Image(_) => ASSET_TYPE_IMAGE,
            AssetKind::Animation(_) => ASSET_TYPE_ANIMATION,
            AssetKind::Material(_) => ASSET_TYPE_MATERIAL,
            AssetKind::Sound(_) => ASSET_TYPE_SOUND,
            AssetKind::RawFile(_) => ASSET_TYPE_RAW_FILE,
            AssetKind::Video(_) => ASSET_TYPE_VIDEO,
        }
    }

    /// The folder exports of this kind go under.
    pub fn export_directory(&self) -> &'static str {
        match self {
            AssetKind::Model(_) => "Models",
            AssetKind::Image(_) => "Images",
            AssetKind::Animation(_) => "Animations",
            AssetKind::Material(_) => "Materials",
            AssetKind::Sound(_) => "Sounds",
            AssetKind::RawFile(_) => "RawFiles",
            AssetKind::Video(_) => "Videos",
        }
    }
}

#[derive(Debug, Default)]
pub struct ModelAsset {
    pub bone_count: u32,
    pub lod_count: u16,
    pub bone_names: Vec<String>,
}

#[derive(Debug)]
pub struct ImageAsset {
    pub width: u16,
    pub height: u16,
    pub format: ImageFormat,
}

impl Default for ImageAsset {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            format: ImageFormat::Unknown,
        }
    }
}

#[derive(Debug, Default)]
pub struct AnimationAsset {
    pub frame_rate: f32,
    pub frame_count: u32,
    pub bone_count: u32,
    pub bone_names: Vec<String>,
}

#[derive(Debug, Default)]
pub struct MaterialAsset {
    pub image_count: u32,
}

#[derive(Debug, Default)]
pub struct SoundAsset {
    pub frame_rate: u32,
    pub frame_count: u32,
    pub channels: u8,
}

impl SoundAsset {
    pub fn length_ms(&self) -> u64 {
        if self.frame_rate == 0 {
            return 0;
        }
        (self.frame_count as f64 / self.frame_rate as f64 * 1000.0) as u64
    }
}

// Compression methods
#[derive(Debug, Clone, Default, Copy)]
pub enum CompressionMethod {
    #[default]
    None,
    ZLib,
}
#[derive(Debug, Clone, Copy)]
pub struct Chunk {
    pub compression: CompressionMethod,
    pub offset: u64,
    pub size: u32,
    pub out: u64,
}
#[derive(Debug, Default)]
pub struct RawFileAsset {
    /// The extension the export is written with.
    pub extension: String,
}

// Video formats
#[derive(Debug, Clone, Default)]
pub enum VideoFormat {
    #[default]
    None,
    Bink,
}

#[derive(Debug, Default)]
pub struct VideoAsset {
    /// The extension the export is written with.
    pub extension: String,
    pub format: VideoFormat,
    pub frame_count: u32,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_denom: u32,
}

impl Asset {
    pub fn new(name: impl Into<String>, location: Location, kind: AssetKind) -> Self {
        Self {
            name: name.into(),
            status: AssetStatus::LOADED,
            location,
            kind,
        }
    }

    /// The last path component, for export file names.
    pub fn file_name(&self) -> &str {
        self.name.rsplit(['/', '\\']).next().unwrap_or(&self.name)
    }

    // Prepare the destination for an export: the folder the asset goes under, and the file name (without extension).
    pub fn prepare_export_destination(&self, type_dir: &Path) -> BonnieResult<PathBuf> {
        let file_name = self.file_name().sanitized();
        if file_name.is_empty() {
            return Err(BonnieError::invalid("asset has an empty export name"));
        }
        fs::create_dir_all(type_dir)?;
        Ok(type_dir.join(file_name))
    }

    /// What the Info column shows.
    pub fn info(&self) -> String {
        if !self.status.is_available() {
            return "N/A".to_string();
        }

        match &self.kind {
            AssetKind::Model(model) => {
                format!("Bones: {} LODs: {}", model.bone_count, model.lod_count)
            }
            AssetKind::Image(image) => {
                format!("Width: {} Height: {}", image.width, image.height)
            }
            AssetKind::Animation(animation) => format!(
                "Framerate: {} Frames: {} Bones: {}",
                animation.frame_rate, animation.frame_count, animation.bone_count
            ),
            AssetKind::Material(material) => format!("Images: {}", material.image_count),
            AssetKind::Sound(sound) => format!(
                "Length: {} Channels: {}",
                format_duration(Duration::from_millis(sound.length_ms())),
                sound.channels
            ),
            AssetKind::RawFile(_) => format!("Size: {}", self.location.size.as_human_bytes()),
            AssetKind::Video(video) => {
                let length = Duration::from_secs(video.frame_count as u64 / video.frame_rate as u64);
                format!("Width: {} Height: {} Length: {}s", video.width, video.height, length.as_secs())
            }
        }
    }

    /// What the search box matches against: the name plus whatever numbers each kind has
    /// (`bones:>100`, `width:2048`, ...).
    pub fn search_asset(&self) -> SearchAsset {
        let search = SearchAsset::new(self.name.clone()).kind_index(self.kind.index() as u8);

        match &self.kind {
            AssetKind::Model(model) => search
                .bone_count(model.bone_count)
                .bone_names(&model.bone_names),
            AssetKind::Animation(animation) => search
                .frame_rate(animation.frame_rate as u32)
                .frame_count(animation.frame_count)
                .bone_count(animation.bone_count)
                .bone_names(&animation.bone_names),
            AssetKind::Image(image) => search
                .width(image.width as u32)
                .height(image.height as u32),
            AssetKind::Sound(sound) => search
                .frame_rate(sound.frame_rate)
                .frame_count(sound.frame_count)
                .channels(sound.channels as u32),
            AssetKind::Video(video) => search
                .width(video.width)
                .height(video.height)
                .frame_rate(video.frame_rate)
                .frame_count(video.frame_count),
            _ => search,
        }
    }

    /// Orders two assets by a column, for the table's sort.
    pub fn compare(&self, other: &Asset, column: usize) -> Ordering {
        match column {
            0 => self.name.cmp(&other.name),
            1 => self.kind.index().cmp(&other.kind.index()),
            2 => self.status.to_string().cmp(&other.status.to_string()),
            3 => self.compare_details(other),
            _ => Ordering::Equal,
        }
    }

    /// Orders by the number the Info column leads with, when both assets are the same kind.
    fn compare_details(&self, other: &Asset) -> Ordering {
        match (&self.kind, &other.kind) {
            (AssetKind::Model(a), AssetKind::Model(b)) => a.bone_count.cmp(&b.bone_count),
            (AssetKind::Image(a), AssetKind::Image(b)) => {
                (a.width as u32 * a.height as u32).cmp(&(b.width as u32 * b.height as u32))
            }
            (AssetKind::Animation(a), AssetKind::Animation(b)) => {
                a.frame_count.cmp(&b.frame_count)
            }
            (AssetKind::Material(a), AssetKind::Material(b)) => a.image_count.cmp(&b.image_count),
            (AssetKind::Sound(a), AssetKind::Sound(b)) => a.length_ms().cmp(&b.length_ms()),
            (AssetKind::RawFile(_), AssetKind::RawFile(_)) => {
                self.location.size.cmp(&other.location.size)
            }
            (AssetKind::Video(a), AssetKind::Video(b)) => {
                (a.width * a.height).cmp(&(b.width * b.height))
            }
            _ => self.kind.index().cmp(&other.kind.index()),
        }
    }
}

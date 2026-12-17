//! What the asset table shows: one [`Asset`] per row, with the per-kind details the Info column
//! and search read.

use flate2::read::{ZlibDecoder};
use porter_utils::AsHumanBytes;
use crate::assets::bink::{BinkAsset};
use crate::assets::drawable::DrawableAsset;
use crate::assets::drawable_dict::DrawableDictAsset;
use crate::assets::image::ImageAsset;
use crate::name_db_manager::{resolve_name32, resolve_name64, NameDBPackageType};
use crate::packages::rpf::rpf_support::AssetType;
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
    pub virtual_size: Option<u64>,
}
impl Location {
    pub fn read_location(&self, is_virtual: bool) -> BonnieResult<Vec<u8>> {
        let mut file = File::open(&self.path)?;

        let size = if is_virtual { self.virtual_size.unwrap_or(self.size) } else { self.decompressed_size.unwrap_or(self.size) };

        let mut buffer = Vec::with_capacity(size as usize);

        if let Some(chunks) = &self.chunks {
            for chunk in chunks {
                let raw = file.read_array_at::<u8>(self.offset + chunk.offset, chunk.size as usize)?;
                match chunk.compression {
                    CompressionMethod::ZLib => { ZlibDecoder::new(raw.as_slice()).read_to_end(&mut buffer)?; }
                    CompressionMethod::None => buffer.extend_from_slice(&raw),
                }
            }
        }
        else {
            buffer = file.read_array_at::<u8>(self.offset, self.size as usize)?;
        }
        Ok(buffer)
    }
}

#[derive(Debug)]
pub struct NameHash {
    pub string: String,
    pub hash: u64,
    pub hash_type: NameDBPackageType
}
impl NameHash {
    pub fn new(prefix: &str, hash: u64, hash_type: NameDBPackageType) -> Self {
        let string = match hash_type {
            NameDBPackageType::RAGE9 => {
                resolve_name64(prefix, &hash_type, hash)
            }
            NameDBPackageType::JOAAT => {
                resolve_name32(prefix, &hash_type, hash as u32)
            }
        };
        Self {
            string,
            hash,
            hash_type,
        }
    }
}

#[derive(Debug)]
pub struct Asset {
    pub name: NameHash,
    pub status: AssetStatus,
    pub location: Location,
    pub kind: AssetKind,
}
impl Asset {
    pub fn name(&self) -> String {
        self.name.string.clone()
    }
    pub fn hash(&self) -> u64 {
        self.name.hash.clone()
    }
}

/// Per-kind metadata, listed in the order the Type column sorts and filters them.
#[derive(Debug)]
pub enum AssetKind {
    Unknown(RawFileAsset),
    Drawable(DrawableAsset),
    Fragment(RawFileAsset),
    DrawableDict(DrawableDictAsset),
    TextureDict(RawFileAsset),
    Bounds(RawFileAsset),
    BVH(RawFileAsset),
    ClipDict(RawFileAsset),
    ParticleFX(RawFileAsset),
    MapData(RawFileAsset),
    MapTypes(RawFileAsset),
    CutsceneAnim(RawFileAsset),
    Navmesh(RawFileAsset),
    AnimScene(RawFileAsset),
    SecondaryMotion(RawFileAsset),
    Script(RawFileAsset),
    Gestures(RawFileAsset),
    TextTable(RawFileAsset),
    Archive(RawFileAsset),
    XML(RawFileAsset),
    RBF(RawFileAsset),
    ShaderCache(RawFileAsset),
    PSO(RawFileAsset),
    GFX(RawFileAsset),
    DDS(RawFileAsset),
    PNG(RawFileAsset),
    MoveNetwork(RawFileAsset),
    PAMH(RawFileAsset),
    AWC(RawFileAsset),
    Bink(BinkAsset),
    Image(ImageAsset),
}

// RPF asset types TODO: Replace AssketKind with this and create `..Asset` structs
// #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
// pub enum AssetType {
//     #[default]
//     Unknown,
//     // ResourceEntry
//     Drawable, Fragment, DrawableDict, TextureDict, Bounds, BVH,
//     ClipDict, ParticleFX, MapData, MapTypes, CutsceneAnim, Navmesh,
//     AnimScene, SecondaryMotion, Script, Gestures, TextTable,
//     // BinaryEntry
//     Archive, XML, RBF, ShaderCache, PSO, GFX, DDS, PNG, MoveNetwork, PAMH, AWC, Bink,
// }

impl AssetKind {
    pub const TYPE_NAMES: &'static [&'static str] = &[
        "Unknown",
        "Drawable",
        "Fragment",
        "DrawableDict",
        "TextureDict",
        "Bounds",
        "BVH",
        "ClipDict",
        "ParticleFX",
        "MapData",
        "MapTypes",
        "CutsceneAnim",
        "Navmesh",
        "AnimScene",
        "SecondaryMotion",
        "Script",
        "Gestures",
        "TextTable",
        "Archive",
        "XML",
        "RBF",
        "ShaderCache",
        "PSO",
        "GFX",
        "DDS",
        "PNG",
        "MoveNetwork",
        "PAMH",
        "AWC",
        "Bink",
        "Image",
    ];

    pub fn tag(&self) -> AssetType {
        match self {
            AssetKind::Unknown(_) => AssetType::Unknown,
            AssetKind::Drawable(_) => AssetType::Drawable,
            AssetKind::Fragment(_) => AssetType::Fragment,
            AssetKind::DrawableDict(_) => AssetType::DrawableDict,
            AssetKind::TextureDict(_) => AssetType::TextureDict,
            AssetKind::Bounds(_) => AssetType::Bounds,
            AssetKind::BVH(_) => AssetType::BVH,
            AssetKind::ClipDict(_) => AssetType::ClipDict,
            AssetKind::ParticleFX(_) => AssetType::ParticleFX,
            AssetKind::MapData(_) => AssetType::MapData,
            AssetKind::MapTypes(_) => AssetType::MapTypes,
            AssetKind::CutsceneAnim(_) => AssetType::CutsceneAnim,
            AssetKind::Navmesh(_) => AssetType::Navmesh,
            AssetKind::AnimScene(_) => AssetType::AnimScene,
            AssetKind::SecondaryMotion(_) => AssetType::SecondaryMotion,
            AssetKind::Script(_) => AssetType::Script,
            AssetKind::Gestures(_) => AssetType::Gestures,
            AssetKind::TextTable(_) => AssetType::TextTable,
            AssetKind::Archive(_) => AssetType::Archive,
            AssetKind::XML(_) => AssetType::XML,
            AssetKind::RBF(_) => AssetType::RBF,
            AssetKind::ShaderCache(_) => AssetType::ShaderCache,
            AssetKind::PSO(_) => AssetType::PSO,
            AssetKind::GFX(_) => AssetType::GFX,
            AssetKind::DDS(_) => AssetType::DDS,
            AssetKind::PNG(_) => AssetType::PNG,
            AssetKind::MoveNetwork(_) => AssetType::MoveNetwork,
            AssetKind::PAMH(_) => AssetType::PAMH,
            AssetKind::AWC(_) => AssetType::AWC,
            AssetKind::Bink(_) => AssetType::Bink,
            AssetKind::Image(_) => AssetType::Image,
        }
    }

    pub fn index(&self) -> usize {
        match self {
            AssetKind::Unknown(_) => 0,
            AssetKind::Drawable(_) => 1,
            AssetKind::Fragment(_) => 2,
            AssetKind::DrawableDict(_) => 3,
            AssetKind::TextureDict(_) => 4,
            AssetKind::Bounds(_) => 5,
            AssetKind::BVH(_) => 6,
            AssetKind::ClipDict(_) => 7,
            AssetKind::ParticleFX(_) => 8,
            AssetKind::MapData(_) => 9,
            AssetKind::MapTypes(_) => 10,
            AssetKind::CutsceneAnim(_) => 11,
            AssetKind::Navmesh(_) => 12,
            AssetKind::AnimScene(_) => 13,
            AssetKind::SecondaryMotion(_) => 14,
            AssetKind::Script(_) => 15,
            AssetKind::Gestures(_) => 16,
            AssetKind::TextTable(_) => 17,
            AssetKind::Archive(_) => 18,
            AssetKind::XML(_) => 19,
            AssetKind::RBF(_) => 20,
            AssetKind::ShaderCache(_) => 21,
            AssetKind::PSO(_) => 22,
            AssetKind::GFX(_) => 23,
            AssetKind::DDS(_) => 24,
            AssetKind::PNG(_) => 25,
            AssetKind::MoveNetwork(_) => 26,
            AssetKind::PAMH(_) => 27,
            AssetKind::AWC(_) => 28,
            AssetKind::Bink(_) => 29,
            AssetKind::Image(_) => 30,
        }
    }

    pub fn type_name(&self) -> &'static str {
        Self::TYPE_NAMES[self.index()]
    }

    /// The colour the Type column tints this kind with.
    pub fn color(&self) -> Color {
        match self {
            AssetKind::Bink(_) => ASSET_TYPE_VIDEO,
            AssetKind::DrawableDict(_) | AssetKind::Drawable(_) | AssetKind::Fragment(_) => ASSET_TYPE_MODEL,
            AssetKind::Image(_) => ASSET_TYPE_IMAGE,
            _ => ASSET_TYPE_RAW_FILE
        }
    }

    /// The folder exports of this kind go under.
    pub fn export_directory(&self) -> &'static str {
        match self {
            // TODO: Not sure if I'm a fan of this
            AssetKind::Drawable(_) => "Drawables",
            AssetKind::DrawableDict(_) => "DrawableDicts",
            AssetKind::Image(_) => "Images",
            AssetKind::Bink(_) => "Videos",
            _ => "Binary",
        }
    }
}

impl Asset {
    pub fn new(name: NameHash, location: Location, kind: AssetKind) -> Self {
        Self {
            name,
            status: AssetStatus::LOADED,
            location,
            kind,
        }
    }

    /// The last path component, for export file names.
    pub fn file_name(&self) -> &str {
        self.name.string.rsplit(['/', '\\']).next().unwrap_or(&self.name.string)
    }

    // Prepare the destination for an export: the folder the asset goes under, and the file name (without extension).
    pub fn prepare_export_destination(&self, type_dir: &Path) -> BonnieResult<PathBuf> {
        let dest = type_dir.join(self.kind.export_directory());
        fs::create_dir_all(&dest)?;
        Ok(dest)
    }

    /// What the Info column shows.
    pub fn info(&self) -> String {
        if !self.status.is_available() {
            return "N/A".to_string();
        }

        match &self.kind {
            // AssetKind::Model(model) => {
            //     format!("Bones: {} LODs: {}", model.bone_count, model.lod_count)
            // }
            // AssetKind::Image(image) => {
            //     format!("Width: {} Height: {}", image.width, image.height)
            // }
            // AssetKind::Animation(animation) => format!(
            //     "Framerate: {} Frames: {} Bones: {}",
            //     animation.frame_rate, animation.frame_count, animation.bone_count
            // ),
            // AssetKind::Material(material) => format!("Images: {}", material.image_count),
            // AssetKind::Sound(sound) => format!(
            //     "Length: {} Channels: {}",
            //     format_duration(Duration::from_millis(sound.length_ms())),
            //     sound.channels
            // ),
            AssetKind::Bink(video) => {
                let length = Duration::from_secs(video.frame_count as u64 / video.frame_rate as u64);
                format!("Width: {} Height: {} Length: {}s", video.width, video.height, length.as_secs())
            }
            AssetKind::Drawable(d) => {
                format!("LODs: {}", d.num_lods)
            }
            AssetKind::DrawableDict(dd) => {
                format!("Drawables: {}", dd.drawable_count)
            }
            AssetKind::Image(img) => {
                format!("Size: {} x {}", img.width, img.height)
            }
            _ => format!("Size: {}", self.location.size.as_human_bytes()),
        }
    }

    /// What the search box matches against: the name plus whatever numbers each kind has
    /// (`bones:>100`, `width:2048`, ...).
    pub fn search_asset(&self) -> SearchAsset {
        let search = SearchAsset::new(self.name.string.clone()).kind_index(self.kind.index() as u8);

        match &self.kind {
            // AssetKind::Model(model) => search
            //     .bone_count(model.bone_count)
            //     .bone_names(&model.bone_names),
            // AssetKind::Animation(animation) => search
            //     .frame_rate(animation.frame_rate as u32)
            //     .frame_count(animation.frame_count)
            //     .bone_count(animation.bone_count)
            //     .bone_names(&animation.bone_names),
            // AssetKind::Image(image) => search
            //     .width(image.width as u32)
            //     .height(image.height as u32),
            // AssetKind::Sound(sound) => search
            //     .frame_rate(sound.frame_rate)
            //     .frame_count(sound.frame_count)
            //     .channels(sound.channels as u32),
            AssetKind::Bink(bink) => search
                .width(bink.width)
                .height(bink.height)
                .frame_rate(bink.frame_rate)
                .frame_count(bink.frame_count),
            _ => search,
        }
    }

    /// Orders two assets by a column, for the table's sort.
    pub fn compare(&self, other: &Asset, column: usize) -> Ordering {
        match column {
            0 => self.name.string.cmp(&other.name.string),
            1 => self.kind.index().cmp(&other.kind.index()),
            2 => self.status.to_string().cmp(&other.status.to_string()),
            3 => self.compare_details(other),
            _ => Ordering::Equal,
        }
    }

    /// Orders by the number the Info column leads with, when both assets are the same kind.
    fn compare_details(&self, other: &Asset) -> Ordering {
        match (&self.kind, &other.kind) {
            // (AssetKind::Model(a), AssetKind::Model(b)) => a.bone_count.cmp(&b.bone_count),
            // (AssetKind::Image(a), AssetKind::Image(b)) => {
            //     (a.width as u32 * a.height as u32).cmp(&(b.width as u32 * b.height as u32))
            // }
            // (AssetKind::Animation(a), AssetKind::Animation(b)) => {
            //     a.frame_count.cmp(&b.frame_count)
            // }
            // (AssetKind::Material(a), AssetKind::Material(b)) => a.image_count.cmp(&b.image_count),
            // (AssetKind::Sound(a), AssetKind::Sound(b)) => a.length_ms().cmp(&b.length_ms()),
            // (AssetKind::RawFile(_), AssetKind::RawFile(_)) => {
            //     self.location.size.cmp(&other.location.size)
            // }
            (AssetKind::Bink(a), AssetKind::Bink(b)) => {
                (a.width * a.height).cmp(&(b.width * b.height))
            }
            _ => self.kind.index().cmp(&other.kind.index()),
        }
    }
}

#[derive(Debug, Default)]
pub struct RawFileAsset {
    /// The extension the export is written with.
    pub extension: String,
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
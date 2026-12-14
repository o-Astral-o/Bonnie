use crate::asset::{Asset, AssetKind, RawFileAsset};
use crate::prelude::*;
use crate::prelude::rpf9_support::load_rpf9;
use crate::name_db_manager::*;
use crate::name_db_manager::NameDBPackageType::{JOAAT, RAGE9};
use crate::packages::metadata::{game_root, parse_metadata};
use crate::prelude::ttpf_support::load_ttpf_folder;
use crate::session::load_file;

// List of known magic numbers, and their corresponding asset type.
pub const MAGIC: &[(&[u8], AssetType)] = &[
    (b"9FPR", AssetType::Archive), (b"RBF0", AssetType::RBF),
    (b"PS\0\t", AssetType::ShaderCache), (b"PSIN", AssetType::PSO),
    (b"GFX", AssetType::GFX), (b"CFX", AssetType::GFX),
    (b"DDS ", AssetType::DDS), (b"\x89PNG", AssetType::PNG),
    (b"MoVE", AssetType::MoveNetwork), (b"PAMH", AssetType::PAMH),
    (b"ADAT", AssetType::AWC), (b"KB2", AssetType::Bink),
];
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
    // TTPF
    Image,
}
impl AssetType {
    pub fn from_magic(h: &[u8]) -> Self {
        let body = h.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(h);
        if body.starts_with(b"<?xml") || (body.len() > 1 && body[0] == b'<' && body[1].is_ascii_alphabetic()) {
            return AssetType::XML;
        }
        MAGIC.iter().find(|(m, _)| h.starts_with(m)).map_or(AssetType::Unknown, |&(_, t)| t)
    }

    pub fn extension(self) -> String {
        let ext =
        match self {
            AssetType::Drawable => "zdr",
            AssetType::Fragment => "zft",
            AssetType::DrawableDict => "zdd",
            AssetType::TextureDict => "ztd",
            AssetType::Bounds => "zbn",
            AssetType::Archive => "rpf",
            AssetType::XML => "xml",
            AssetType::RBF => "rbf",
            AssetType::ShaderCache => "psocache",
            AssetType::PSO => "pso",
            AssetType::GFX => "gfx",
            AssetType::DDS => "dds",
            AssetType::PNG => "png",
            AssetType::AWC => "awc",
            AssetType::Bink => "bk2",
            _ => "bin",
        };
        ext.to_string()
    }

    // Pair AssetType with AssetKind TODO: Replace AssetKind in favor of AssetType
    pub fn kind(self, extension: String) -> AssetKind {
        match self {
            AssetType::Drawable => AssetKind::Drawable(Default::default()),
            AssetType::Fragment => AssetKind::Fragment(RawFileAsset { extension }),
            AssetType::DrawableDict => AssetKind::DrawableDict(Default::default()),
            AssetType::TextureDict => AssetKind::TextureDict(RawFileAsset { extension }),
            AssetType::Bounds => AssetKind::Bounds(RawFileAsset { extension }),
            AssetType::BVH => AssetKind::BVH(RawFileAsset { extension }),
            AssetType::ClipDict => AssetKind::ClipDict(RawFileAsset { extension }),
            AssetType::ParticleFX => AssetKind::ParticleFX(RawFileAsset { extension }),
            AssetType::MapData => AssetKind::MapData(RawFileAsset { extension }),
            AssetType::MapTypes => AssetKind::MapTypes(RawFileAsset { extension }),
            AssetType::CutsceneAnim => AssetKind::CutsceneAnim(RawFileAsset { extension }),
            AssetType::Navmesh => AssetKind::Navmesh(RawFileAsset { extension }),
            AssetType::AnimScene => AssetKind::AnimScene(RawFileAsset { extension }),
            AssetType::SecondaryMotion => AssetKind::SecondaryMotion(RawFileAsset { extension }),
            AssetType::Script => AssetKind::Script(RawFileAsset { extension }),
            AssetType::Gestures => AssetKind::Gestures(RawFileAsset { extension }),
            AssetType::TextTable => AssetKind::TextTable(RawFileAsset { extension }),
            AssetType::Archive => AssetKind::Archive(RawFileAsset { extension }),
            AssetType::XML => AssetKind::XML(RawFileAsset { extension }),
            AssetType::RBF => AssetKind::RBF(RawFileAsset { extension }),
            AssetType::ShaderCache => AssetKind::ShaderCache(RawFileAsset { extension }),
            AssetType::PSO => AssetKind::PSO(RawFileAsset { extension }),
            AssetType::GFX => AssetKind::GFX(RawFileAsset { extension }),
            AssetType::DDS => AssetKind::DDS(RawFileAsset { extension }),
            AssetType::PNG => AssetKind::PNG(RawFileAsset { extension }),
            AssetType::MoveNetwork => AssetKind::MoveNetwork(RawFileAsset { extension }),
            AssetType::PAMH => AssetKind::PAMH(RawFileAsset { extension }),
            AssetType::AWC => AssetKind::AWC(RawFileAsset { extension }),
            AssetType::Bink => AssetKind::Bink(Default::default()),
            _ => AssetKind::Unknown(RawFileAsset { extension }),
        }
    }
}

pub fn load_rpf(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Ensure we haven't loaded already
    if !load_file(&path) {
        return Ok(vec![]);
    }

    // Ensure all TTPF files are loaded
    assets.append(&mut load_ttpf_folder(game_root(path)?)?);

    // Read magic
    let mut file = File::open(path)?;

    // Check magic
    match file.read_array_at::<u8>(0, 4)?.as_slice() {
        // 'RPF9'
        b"9FPR" => {
            // Ensure RAGE9 name-db is loaded TODO: Maybe move this so it isn't called once per file
            load_name_db(vec![RAGE9, JOAAT])?;
            
            // Parse RPF9 assets
            let mut data = load_rpf9(path)?;
            assets.append(&mut data.assets);
        }
        _ => return Err(BonnieError::Unsupported("Unknown RPF format".to_string())),
    }

    // Parse metadata XML files
    // parse_metadata(path, &mut assets)?;

    Ok(assets)
}
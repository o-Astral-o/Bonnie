use crate::asset::{Asset, AssetKind, RawFileAsset};
use crate::prelude::*;
use crate::prelude::rpf9_support::load_rpf9;
use crate::name_db_manager::*;
use crate::name_db_manager::NameDBPackageType::RAGE9;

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
}
impl AssetType {
    pub fn from_magic(h: &[u8]) -> Self {
        let body = h.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(h);
        if body.starts_with(b"<?xml") || (body.len() > 1 && body[0] == b'<' && body[1].is_ascii_alphabetic()) {
            return AssetType::XML;
        }
        MAGIC.iter().find(|(m, _)| h.starts_with(m)).map_or(AssetType::Unknown, |&(_, t)| t)
    }

    pub fn extension(self) -> &'static str {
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
        }
    }

    // Pair AssetType with AssetKind TODO: Replace AssetKind in favor of AssetType
    pub fn kind(self, extension: String) -> AssetKind {
        match self {
            AssetType::Drawable => AssetKind::Drawable(Default::default()),
            AssetType::Fragment => AssetKind::Fragment(Default::default()),
            AssetType::DrawableDict => AssetKind::DrawableDict(Default::default()),
            AssetType::TextureDict => AssetKind::TextureDict(Default::default()),
            AssetType::Bounds => AssetKind::Bounds(Default::default()),
            AssetType::BVH => AssetKind::BVH(Default::default()),
            AssetType::ClipDict => AssetKind::ClipDict(Default::default()),
            AssetType::ParticleFX => AssetKind::ParticleFX(Default::default()),
            AssetType::MapData => AssetKind::MapData(Default::default()),
            AssetType::MapTypes => AssetKind::MapTypes(Default::default()),
            AssetType::CutsceneAnim => AssetKind::CutsceneAnim(Default::default()),
            AssetType::Navmesh => AssetKind::Navmesh(Default::default()),
            AssetType::AnimScene => AssetKind::AnimScene(Default::default()),
            AssetType::SecondaryMotion => AssetKind::SecondaryMotion(Default::default()),
            AssetType::Script => AssetKind::Script(Default::default()),
            AssetType::Gestures => AssetKind::Gestures(Default::default()),
            AssetType::TextTable => AssetKind::TextTable(Default::default()),
            AssetType::Archive => AssetKind::Archive(Default::default()),
            AssetType::XML => AssetKind::XML(Default::default()),
            AssetType::RBF => AssetKind::RBF(Default::default()),
            AssetType::ShaderCache => AssetKind::ShaderCache(Default::default()),
            AssetType::PSO => AssetKind::PSO(Default::default()),
            AssetType::GFX => AssetKind::GFX(Default::default()),
            AssetType::DDS => AssetKind::DDS(Default::default()),
            AssetType::PNG => AssetKind::PNG(Default::default()),
            AssetType::MoveNetwork => AssetKind::MoveNetwork(Default::default()),
            AssetType::PAMH => AssetKind::PAMH(Default::default()),
            AssetType::AWC => AssetKind::AWC(Default::default()),
            AssetType::Bink => AssetKind::Bink(Default::default()),
            _ => AssetKind::Unknown(RawFileAsset { extension }),
        }
    }
}

pub fn load_rpf(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Read magic
    let mut file = File::open(path)?;

    // Check magic
    match file.read_array_at::<u8>(0, 4)?.as_slice() {
        // 'RPF9'
        b"9FPR" => {
            // Ensure RAGE9 name-db is loaded TODO: Maybe move this so it isn't called once per file
            load_name_db(vec![RAGE9])?;
            
            // Parse RPF9 assets
            let mut data = load_rpf9(path)?;
            assets.append(&mut data.assets);
        }
        _ => return Err(BonnieError::Unsupported("Unknown RPF format".to_string())),
    }

    Ok(assets)
}
use crate::assets::AssetType;
use crate::prelude::*;
use crate::prelude::rpf9_support::{
    load_rpf9
};

// List of known magic numbers, and their corresponding asset type.
pub const MAGIC: &[(&[u8], AssetType)] = &[
    (b"9FPR", AssetType::Archive), (b"RBF0", AssetType::RBF),
    (b"PS\0\t", AssetType::ShaderCache), (b"PSIN", AssetType::PSO),
    (b"GFX", AssetType::GFX), (b"CFX", AssetType::GFX),
    (b"DDS ", AssetType::DDS), (b"\x89PNG", AssetType::PNG),
    (b"MoVE", AssetType::MoveNetwork), (b"PAMH", AssetType::PAMH),
    (b"ADAT", AssetType::AWC), (b"KB2", AssetType::Bink),
];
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
            AssetType::Drawable | AssetType::Fragment | AssetType::DrawableDict => AssetKind::Model(Default::default()),
            AssetType::TextureDict | AssetType::DDS | AssetType::PNG => AssetKind::Image(Default::default()),
            AssetType::ClipDict | AssetType::CutsceneAnim => AssetKind::Animation(Default::default()),
            AssetType::AWC => AssetKind::Sound(Default::default()),
            AssetType::Bink => AssetKind::Video(Default::default()),
            _ => AssetKind::RawFile(RawFileAsset { extension }),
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
            let mut data = load_rpf9(path)?;
            assets.append(&mut data.assets);
        }
        _ => return Err(BonnieError::Unsupported("Unknown RPF format".to_string())),
    }

    Ok(assets)
}
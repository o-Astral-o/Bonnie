use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::asset::Asset;
use crate::prelude::{BonnieError, BonnieResult, SeekReadExt};
use crate::prelude::ttpf9_support::{load_ttpf9};
use crate::session::{load_file};
use walkdir::WalkDir;
use bcpack::ttpf::{Store, Texture};

pub struct TextureStore {
    pub store: Arc<Store>,
    pub textures: Vec<Texture>,
}

// Load all TTPF files in a folder, recursively.
pub fn load_ttpf_folder(root: PathBuf) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Find all TTPF files
    let paths = WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .map_or(false, |x| x.eq_ignore_ascii_case("ttpf"))
        })
        .map(|e| e.into_path());
    
    // Load found TTPF files
    for path in paths {
        let mut data = load_ttpf(&path)?;
        assets.append(&mut data);
    }
    
    Ok(assets)
}

// Load a single TTPF file.
pub fn load_ttpf(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Ensure we haven't loaded already
    if !load_file(&path) {
        return Ok(vec![]);
    }

    // Read magic
    let mut file = File::open(path)?;

    // Check magic
    match file.read_array_at::<u8>(0, 4)?.as_slice() {
        b"RDS5" => {
            // Parse TTPF9 assets
            assets.append(&mut load_ttpf9(path)?);
        }
        _ => return Err(BonnieError::Unsupported("Unknown TTPF format".to_string())),
    }

    Ok(assets)
}
use std::fs::File;
use std::path::{Path};
use crate::asset::Asset;
use crate::name_db_manager::load_name_db;
use crate::name_db_manager::NameDBPackageType::{JOAAT, RAGE9};
use crate::prelude::{BonnieError, BonnieResult, SeekReadExt};
use crate::prelude::ttpf9_support::{load_ttpf9};

pub fn load_ttpf(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Read magic
    let mut file = File::open(path)?;

    // Check magic
    match file.read_array_at::<u8>(0, 4)?.as_slice() {
        b"RDS5" => {
            // Ensure RAGE9 name-db is loaded TODO: Maybe move this so it isn't called once per file
            load_name_db(vec![RAGE9, JOAAT])?;

            // Parse TTPF9 assets
            let mut data = load_ttpf9(path)?;
            assets.append(&mut data.assets);
        }
        _ => return Err(BonnieError::Unsupported("Unknown TTPF format".to_string())),
    }

    Ok(assets)
}
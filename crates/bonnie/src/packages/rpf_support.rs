use crate::prelude::*;
use crate::prelude::rpf9_support::{
    load_rpf9
};

pub fn load_rpf(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Read magic
    let mut file = File::open(path)?;

    let magic = file.read_be_u32_at(0)?;
    println!("Magic: {:08X}", magic);
    match magic {
        // 'RPF9'
        0x39465052 => {
            assets.append(&mut load_rpf9(path)?);
        }
        _ => return Err(BonnieError::Unsupported("Unknown RPF format".to_string())),
    }

    Ok(assets)
}
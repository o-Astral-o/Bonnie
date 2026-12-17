use std::sync::OnceLock;
use porter_utils::NameDatabase;
use crate::prelude::BonnieResult;
use crate::rdb;

static NAME_DATABASE: OnceLock<[NameDatabase; 2]> = OnceLock::new();

pub const HASH_PKG_PATH: &str = "hash_pkg\\";
pub const RDB_EXT: &str = ".rdb";

pub const NAME_DB: [&str; 2] = [
    rdb!("rage9"),
    rdb!("joaat"),
];

#[derive(Debug, Clone, Hash, Eq, PartialEq, Copy)]
pub enum NameDBPackageType {
    RAGE9,
    JOAAT,
}

// Load all name database files, once
pub fn load_name_db() -> BonnieResult<()> {
    if NAME_DATABASE.get().is_some() {
        return Ok(());
    }
    let dbs = [
        NameDatabase::load(NAME_DB[NameDBPackageType::RAGE9 as usize])?,
        NameDatabase::load(NAME_DB[NameDBPackageType::JOAAT as usize])?,
    ];
    let _ = NAME_DATABASE.set(dbs);
    Ok(())
}

// Attempt to resolve a name from a hash
fn lookup_name(db_type: &NameDBPackageType, hash: u64) -> Option<String> {
    NAME_DATABASE.get()?[*db_type as usize].get(&hash).cloned()
}

// 64-bit hashes: falls back to `{asset}_{hash:016X}`.
pub fn resolve_name64(asset: &str, db_type: &NameDBPackageType, hash: u64) -> String {
    lookup_name(db_type, hash).unwrap_or_else(|| format!("{asset}_{hash:016X}"))
}
// 32-bit hashes: falls back to `{asset}_{hash:08X}`.
pub fn resolve_name32(asset: &str, db_type: &NameDBPackageType, hash: u32) -> String {
    lookup_name(db_type, hash as u64).unwrap_or_else(|| format!("{asset}_{hash:08X}"))
}
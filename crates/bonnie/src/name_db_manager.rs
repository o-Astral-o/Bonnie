use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};
use porter_utils::NameDatabase;
use crate::prelude::BonnieResult;
use crate::rdb;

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

#[derive(Debug, Clone)]
pub struct NameDBManager {
    pub databases: HashMap<NameDBPackageType, NameDatabase>,
}
impl NameDBManager {
    pub fn new() -> Self {
        Self {
            databases: HashMap::new(),
        }
    }
}

static NAMES: LazyLock<RwLock<NameDBManager>> =
    LazyLock::new(|| RwLock::new(NameDBManager { databases: HashMap::new() }));

// Load selected name database files into manager
pub fn load_name_db(types: Vec<NameDBPackageType>) -> BonnieResult<()> {
    let mut manager = NAMES.write().unwrap();
    for db_type in types {
        if !manager.databases.contains_key(&db_type) {
            let db = NameDatabase::load(NAME_DB[db_type as usize])?;
            manager.databases.insert(db_type, db);
        }
    }
    Ok(())
}

// Attempt to resolve a name from a hash, falling back to `{asset}_{hash}` if not found
pub fn resolve_name(asset: &str, db_type: &NameDBPackageType, hash: u64) -> String {
    let manager = NAMES.read().unwrap();
    manager
        .databases
        .get(db_type)
        .and_then(|db| db.get(&hash))
        .cloned()
        .unwrap_or_else(|| format!("{asset}_{hash:016X}"))
}
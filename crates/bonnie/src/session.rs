use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};
use porter_utils::NameDatabase;
use crate::asset::Asset;
use crate::name_db_manager::NameDBPackageType;

pub struct BonnieSession {
    pub root: PathBuf,
    pub name_db: HashMap<NameDBPackageType, NameDatabase>,
    pub loaded_files: HashSet<PathBuf>,
    pub image_table: HashMap<u64, usize>, // Map image hash to index in asset pool
}
impl BonnieSession {
    pub fn new() -> Self {
        Self {
            root: PathBuf::new(),
            name_db: HashMap::new(),
            loaded_files: HashSet::new(),
            image_table: HashMap::new(),
        }
    }
}

pub(crate)static SESSION: LazyLock<RwLock<BonnieSession>> = LazyLock::new(|| RwLock::new(BonnieSession::new()));

pub fn load_file(path: &Path) -> bool {
    SESSION.write().unwrap().loaded_files.insert(path.to_path_buf())
}

pub fn push_image(hash: u64, index: usize) {
    SESSION.write().unwrap().image_table.insert(hash, index);
}

pub fn pull_image(hash: u64) -> Option<usize> {
    SESSION.read().unwrap().image_table.get(&hash).copied()
}
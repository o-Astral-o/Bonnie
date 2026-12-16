use std::collections::{HashMap, HashSet};
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};
use porter_utils::NameDatabase;
use bcpack::ttpf::{Store, Texture};
use crate::name_db_manager::NameDBPackageType;
use crate::prelude::BonnieResult;
use crate::prelude::ttpf_support::TextureStore;

pub struct BonnieSession {
    pub root: PathBuf,
    pub name_db: HashMap<NameDBPackageType, NameDatabase>,
    pub loaded_files: HashSet<PathBuf>,
    pub texture_stores: Vec<TextureStore>,
    pub texture_lookup: HashMap<u64, (usize, usize)>,
}
impl BonnieSession {
    pub fn new() -> Self {
        Self {
            root: PathBuf::new(),
            name_db: HashMap::new(),
            loaded_files: HashSet::new(),
            texture_stores: vec![],
            texture_lookup: HashMap::new(),
        }
    }
}

pub(crate)static SESSION: LazyLock<RwLock<BonnieSession>> = LazyLock::new(|| RwLock::new(BonnieSession::new()));

pub fn game_root(path: &Path) -> BonnieResult<PathBuf> {
    // Recursively search backwards for `appxmanifest.xml`
    let mut path = path.to_path_buf();
    while path.parent().unwrap() != path {
        if path.join("appxmanifest.xml").is_file() {
            return Ok(path);
        }
        path = path.parent().unwrap().to_path_buf();
    }
    Ok(Err("Couldn't find appmanifest.xml")?)
}

pub fn load_file(path: &Path) -> bool {
    SESSION.write().unwrap().loaded_files.insert(path.to_path_buf())
}

// Add a texture store to the session & return its index
pub fn push_store(store: Store) -> usize {
    let mut session = SESSION.write().unwrap();
    let store_index = session.texture_stores.len();

    // Get textures
    let textures = store.textures().unwrap();

    // Index by hash
    for (position, texture) in textures.iter().enumerate() {
        match session.texture_lookup.entry(texture.hash) {
            Entry::Vacant(slot) => {
                slot.insert((store_index, position));
            }
            // Skip if already indexed by another store
            _ => {
                continue;
            }
            // Entry::Occupied(existing) => {
            //     let (kept_store, _) = *existing.get();
            //     println!(
            //         "duplicate texture hash {:016X}: kept store {}, ignored store {}",
            //         texture.hash, kept_store, store_index
            //     );
            // }
        }
    }

    session.texture_stores.push(TextureStore {
        store: Arc::new(store),
        textures,
    });
    store_index
}

// Get a texture store by index
pub fn get_store(index: usize) -> Option<Arc<Store>> {
    SESSION.read().unwrap().texture_stores.get(index).map(|entry| entry.store.clone())
}

pub fn find_texture(hash: u64) -> Option<(Arc<Store>, Texture)> {
    let session = SESSION.read().unwrap();
    let &(store_index, position) = session.texture_lookup.get(&hash)?;
    let entry = session.texture_stores.get(store_index)?;
    Some((entry.store.clone(), entry.textures.get(position)?.clone()))
}
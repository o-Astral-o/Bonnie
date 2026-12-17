use std::collections::{HashMap, HashSet};
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use bcpack::ttpf::{Store, Texture};
use crate::asset::Asset;
use crate::prelude::ttpf_support::TextureStore;

static LIBRARY: LazyLock<RwLock<AssetLibrary>> = LazyLock::new(|| RwLock::new(AssetLibrary::new()));

pub fn read() -> RwLockReadGuard<'static, AssetLibrary> {
    LIBRARY.read().unwrap_or_else(PoisonError::into_inner)
}
pub fn write() -> RwLockWriteGuard<'static, AssetLibrary> {
    LIBRARY.write().unwrap_or_else(PoisonError::into_inner)
}

pub struct AssetLibrary {
    /// Root of the current game.
    pub root: PathBuf,
    // List of files loaded from the game.
    pub loaded_files: HashSet<PathBuf>,
    /// Everything loaded, in load order.
    pub assets: Vec<Asset>,
    pub asset_lookup: HashMap<u64, Vec<usize>>,
    // Texture stores & lookup map.
    pub texture_stores: Vec<TextureStore>,
    pub texture_lookup: HashMap<u64, (usize, usize)>,
}
impl AssetLibrary {
    pub fn new() -> Self {
        Self {
            root: PathBuf::new(),
            loaded_files: HashSet::new(),
            assets: Vec::new(),
            asset_lookup: HashMap::new(),
            texture_stores: vec![],
            texture_lookup: HashMap::new(),
        }
    }

    // Resolve game root from one of its file paths.
    pub fn resolve_root(&mut self, path: &Path) {
        // Check if already initialized
        if !self.root.as_os_str().is_empty() {
            return;
        }

        // Recursively search backwards for `common.rpf`/"common_0.rpf"
        // This is the best identifier I can think of.
        // This should always be present at the root of all RAGE games.
        let mut path = path.to_path_buf();
        while path.parent().unwrap() != path {
            if path.join("common.rpf").is_file() ||
                path.join("common_0.rpf").is_file() {
                // Found, set root and return.
                self.root = path.to_path_buf();
                return;
            }
            path = path.parent().unwrap().to_path_buf();
        }
    }

    // Track a file from the game to avoid duplicate parsing.
    pub fn track_file(&mut self, path: &Path) -> bool {
        self.loaded_files.insert(path.to_path_buf())
    }
}

/// Asset pool and lookup map.
impl AssetLibrary {
    // Add a list of assets to the pool & lookup
    pub fn push_assets(&mut self, assets: Vec<Asset>) {
        for asset in assets {
            // Add to lookup map
            match self.asset_lookup.entry(asset.hash()) {
                Entry::Vacant(slot) => {
                    slot.insert(vec![self.assets.len()]);
                }
                Entry::Occupied(mut existing) => {
                    existing.get_mut().push(self.assets.len());
                }
            }
            // Push asset
            self.assets.push(asset);
        }
    }

    // Find the first asset of a given type by hash
    pub fn find_asset_type(&mut self, hash: u64) -> Option<(Arc<Store>, Texture)> {
        let &(store_index, position) = self.texture_lookup.get(&hash)?;
        let entry = self.texture_stores.get(store_index)?;
        Some((entry.store.clone(), entry.textures.get(position)?.clone()))
    }
}

/// Texture stores and lookup map.
impl AssetLibrary {
    // Add a texture store to the session & return its index
    pub fn push_store(&mut self, store: Store) -> usize {
        let store_index = self.texture_stores.len();

        // Get textures
        let textures = store.textures().unwrap();

        // Index by hash
        for (position, texture) in textures.iter().enumerate() {
            match self.texture_lookup.entry(texture.hash) {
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

        self.texture_stores.push(TextureStore {
            store: Arc::new(store),
            textures,
        });
        store_index
    }

    // Get a texture store by index
    pub fn get_store(&mut self, index: usize) -> Option<Arc<Store>> {
        self.texture_stores.get(index).map(|entry| entry.store.clone())
    }

    // Find a texture from its store by hash
    pub fn find_texture(&self, hash: u64) -> Option<(Arc<Store>, Texture)> {
        let &(store_index, position) = self.texture_lookup.get(&hash)?;
        let entry = self.texture_stores.get(store_index)?;
        Some((entry.store.clone(), entry.textures.get(position)?.clone()))
    }
}
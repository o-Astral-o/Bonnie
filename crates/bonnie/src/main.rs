#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod asset_manager;
mod assets;
pub mod prelude;
mod utility;
mod packages;
pub mod asset;
pub mod name_db_manager;
pub mod asset_library;

use asset_manager::AssetManager;
use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    const VERSION: &str = env!("CARGO_PKG_VERSION");

    tessera_app::initialize(AssetManager::new())
        .version(VERSION)
        .name("Bonnie")
        .description("Asset extractor for RAGE (Rockstar Advanced Game Engine)")
        .default_columns()
        .asset_type_filter_options(asset::AssetKind::TYPE_NAMES.iter().copied())
        .file_filter("RAGE Package Files (*.rpf, *.ttpf)", vec!["rpf", "ttpf"])
        .file_filter("All files (*.*)", vec!["*"])
        .run();
}

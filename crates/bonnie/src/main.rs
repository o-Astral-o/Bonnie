#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod asset_manager;
mod assets;
pub mod prelude;
mod utility;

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
        // The file picker's filter: swap in the game's container extensions.
        .file_filter("All files (*.*)", vec!["*"])
        .file_filter("RAGE Package Files (*.rpf)", vec!["rpf"])
        .run();
}

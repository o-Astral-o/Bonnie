use std::path::Path;
use porter_texture::{Image, ImageFormat};
use tessera_app::AssetStatus;
use crate::asset::{AssetKind, Location};
use crate::asset_manager::AssetDefinition;
use crate::assets::drawable::{export_drawable};
use crate::name_db_manager::NameDBPackageType::RAGE9;
use crate::name_db_manager::resolve_name64;
use crate::prelude::{Asset, BonnieResult};
use crate::prelude::ttpf9_support::{TTPF9IndexEntry};

#[derive(Debug)]
pub struct ImageAsset {
    pub hash: u64,
    pub width: u32,
    pub height: u32,
    pub format: ImageFormat,
}

pub static IMAGE_DEFINITION: AssetDefinition = AssetDefinition {
    export: export_drawable,
};

pub fn image_asset(path: &Path, hash: u64, entry: TTPF9IndexEntry) -> BonnieResult<Asset> {
    // Return asset
    Ok(Asset {
        name: resolve_name64("Image", &RAGE9, hash),
        status: AssetStatus::LOADED,
        location: Location {
            path: path.to_path_buf(),
            offset: entry.virtual_offset(),
            size: 0,
            decompressed_size: None,
            chunks: None,
            virtual_size: None
        },
        kind: AssetKind::Image(
            ImageAsset {
                hash,
                width: entry.width(),
                height: entry.height(),
                format: entry.dxgi_format(),
            }
        ),
    })
}

// Translates Image asset to porter-lib Image
pub fn translate_image(asset: &Asset) -> BonnieResult<Image> {
    let AssetKind::Image(image_asset) = &asset.kind else { return Err("Asset is not an Image".into()); };

    // TODO: Read image data & create porter-lib Image
    let out = Image::new(image_asset.width, image_asset.height, image_asset.format)?;

    Ok(out)
}
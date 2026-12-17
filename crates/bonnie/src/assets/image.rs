use std::path::{Path, PathBuf};
use porter_texture::{Image, ImageConvertOptions, ImageFormat};
use tessera_app::{AssetStatus, Settings};
use crate::asset::{AssetKind, Location, NameHash};
use crate::name_db_manager::NameDBPackageType::RAGE9;
use crate::prelude::{Asset, BonnieResult};
use std::sync::{Arc, LazyLock};
use bcpack::{bc1::{QuadTable, Window}, ttpf::Store, TextureDecoder};
use bcpack::ttpf::Texture;
use crate::asset_library;
use crate::asset_manager::AssetDefinition;

static BC1_WINDOW: LazyLock<Window> = LazyLock::new(Window::default_table);
static BC1_QUADS: LazyLock<QuadTable> = LazyLock::new(QuadTable::default_table);

#[derive(Debug)]
pub struct ImageAsset {
    pub hash: u64,
    pub width: u32,
    pub height: u32,
}

pub static IMAGE_DEFINITION: AssetDefinition = AssetDefinition {
    export: export_image_asset,
};

// Create Image asset from ttpf texture
pub fn image_asset(texture: Texture) -> BonnieResult<Asset> {
    // Return asset
    Ok(Asset {
        name: NameHash::new(
            "Image",
            texture.hash,
            RAGE9
        ),
        status: AssetStatus::LOADED,
        location: Location {
            path: PathBuf::new(),
            offset: 0,
            size: 0,
            decompressed_size: None,
            chunks: None,
            virtual_size: None
        },
        kind: AssetKind::Image(
            ImageAsset {
                hash: texture.hash,
                width: texture.width,
                height: texture.height,
            }
        ),
    })
}

// Translates store image to porter-lib Image
pub fn translate_image(store: Arc<Store>, texture: &mut Texture) -> BonnieResult<Image> {

    // Single-mip textures have no mip tail, without this the tiny ones decode blank
    if texture.mips == 1 {
        texture.non_tail = 1;
    }

    // Decompress + deswizzle
    let surfaces = TextureDecoder::new(&store, &BC1_WINDOW, &BC1_QUADS).subresources(&texture)?;

    // One porter frame per slice/face
    let mut result = Image::with_mipmaps(texture.width, texture.height, texture.mips, ImageFormat::from_dxgi_format(texture.dxgi)?)?;
    for mips in surfaces {
        let frame = result.create_frame()?;
        let blocks: Vec<u8> = mips.into_iter().flat_map(|mip| mip.blocks).collect();
        frame.buffer_mut().copy_from_slice(&blocks);
    }

    Ok(result)
}

// Exports an Image asset
pub fn export_image_asset(asset: &Asset, settings: &Settings, destination: &Path) -> BonnieResult<()> {
    let AssetKind::Image(image_asset) = &asset.kind else { return Err("Asset is not an Image".into()); };

    // Get store & texture
    let (store, mut texture) = asset_library::read().find_texture(image_asset.hash).ok_or(format!("Image: {} not found in texture cache", image_asset.hash))?;

    // Translate into porter-lib Image
    let mut image = translate_image(store, &mut texture)?;

    // Save
    save_image(&mut image, settings, destination, asset.name.string.clone())?;

    Ok(())
}

pub fn save_image(image: &mut Image, settings: &Settings, destination: &Path, name: String) -> BonnieResult<()> {
    // Convert if necessary
    let file_type = settings.image_file_type();
    image.convert(
        image.format_for_file_type(file_type),
        ImageConvertOptions::None
    )?;

    // Save
    image.save(destination.join(name).with_extension(file_type.as_ref()), file_type)?;

    Ok(())
}
use std::path::{Path};
use porter_texture::{ImageFormat};
use tessera_app::Settings;
use bcpack::ttpf::Store;
use crate::asset::Asset;
use crate::asset_library;
use crate::assets::image::{image_asset};
use crate::prelude::{BonnieResult};

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TTPF9Header {
    pub magic: u32, // 'RDS5'
    pub chunk_count: u32, // Chunk array is (chunk_count - 1) entries, so this value is actually highest index
    pub virtual_size_raw: u64, // 0..39 = virtual_size
    pub unk: u32,
    pub pad: u32,
}
impl TTPF9Header {
    pub fn virtual_size(&self) -> u64 { self.virtual_size_raw & 0xFF_FFFF_FFFF }
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TTPF9ChunkEntry {
    pub raw: u64
}
impl TTPF9ChunkEntry {
    pub fn file_offset(&self) -> u64 { (self.raw & 0x3FF_FFFF) << 8 }
    pub fn virtual_offset(&self) -> u64 {
        0x1000 + ((self.raw >> 32) & 0xF_FFFF) *
            0x4000 + ((self.raw >> 30) & 0x3) *
            0x1000
    }
    pub fn codec(&self) -> TTPF9Codec {
        let val = ((self.raw >> 24) & 0x3C) as u8;
        match val {
            0x00 => TTPF9Codec::Stored,
            0x20 => TTPF9Codec::Zlib,
            0x04 => TTPF9Codec::BcPack1,
            0x0C => TTPF9Codec::BcPack3,
            0x10 => TTPF9Codec::BcPack4,
            0x14 => TTPF9Codec::BcPack5,
            0x18 => TTPF9Codec::BcPack6H,
            0x1C => TTPF9Codec::BcPack7,
            other => TTPF9Codec::Unknown(other),
        }
    }
    pub fn padding(&self) -> u64 { self.raw >> 52 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TTPF9Codec {
    Stored,
    Zlib,
    BcPack1,
    BcPack3,
    BcPack4,
    BcPack5,
    BcPack6H,
    BcPack7,
    Unknown(u8),
}
impl TTPF9Codec {
    pub fn is_bcpack(&self) -> bool {
        !matches!(self, Self::Stored | Self::Zlib | Self::Unknown(_))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TTPF9Chunk {
    pub file_offset: u64,
    pub stored_size: u64,
    pub virtual_offset: u64,
    pub virtual_size: u64,
    pub codec: TTPF9Codec,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TTPF9IndexHeader {
    pub magic: u32, // 'ETPF'
    pub version: u32,
    pub entry_count: u32,
    pub unk: u32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TTPF9IndexEntry {
    pub raw: u64,
    pub location: u64,
}
impl TTPF9IndexEntry {
    pub fn width(&self) -> u32 {
        (self.raw & 0x3FFF) as u32 + 1
    }
    pub fn height(&self) -> u32 {
        ((self.raw >> 14) & 0x3FFF) as u32 + 1
    }
    pub fn mip_field(&self) -> u32 {
        ((self.raw >> 28) & 0xF) as u32
    }
    pub fn flags(&self) -> u32 {
        ((self.raw >> 32) & 0x7) as u32
    }
    pub fn dxgi_format(&self) -> ImageFormat {
        let format = ((self.raw >> 35) & 0x7F) as u32;
        ImageFormat::from_dxgi_format(format).unwrap()
    }
    pub fn array_size(&self) -> u32 {
        ((self.raw >> 42) & 0x3FF) as u32 + 1
    }
    pub fn kind(&self) -> u32 {
        ((self.raw >> 52) & 0xF) as u32
    }
    pub fn tile_mode(&self) -> u32 {
        ((self.raw >> 56) & 0xF) as u32
    }
    pub fn first_page(&self) -> u64 {
        self.location & 0x1F_FFFF
    }
    pub fn virtual_offset(&self) -> u64 {
        self.first_page() * 0x1000 + 0x1000
    }
}

pub fn load_ttpf9(path: &Path, _: &Settings) -> BonnieResult<Vec<Asset>> {
    // Read texture list, then hand the store to the session
    let store = Store::open(path)?;
    let textures = store.textures()?;
    asset_library::write().push_store(store);

    // Create image assets
    textures
        .into_iter()
        .map(|texture| image_asset(texture))
        .collect()
}
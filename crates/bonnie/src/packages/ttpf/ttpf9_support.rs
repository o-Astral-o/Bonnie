use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use porter_texture::{ImageFormat};
use porter_utils::{SeekExt, StructReadExt, VecReadExt};
use crate::asset::Asset;
use crate::assets::image::image_asset;
use crate::prelude::{BonnieResult};
use crate::session::push_image;

pub struct TTPFData {
    // File data
    pub path: PathBuf,
    pub file: File,
    pub file_len: u64,
    // Entry data
    pub chunks: Vec<TTPF9Chunk>,
    pub entries: HashMap<u64, TTPF9IndexEntry>,
    // Asset data
    pub assets: Vec<Asset>,
}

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

pub fn load_ttpf9(path: &Path) -> BonnieResult<TTPFData> {
    // Initialize TTPFData
    let mut data = TTPFData {
        path: path.to_path_buf(),
        file: File::open(path)?,
        file_len: path.metadata()?.len(),
        chunks: vec![],
        entries: HashMap::new(),
        assets: Vec::new(),
    };

    // Read header
    let header = data.file.read_struct::<TTPF9Header>()?;

    // Read chunk info
    let entries = data.file.read_vec::<TTPF9ChunkEntry>((header.chunk_count - 1) as usize)?;
    for pair in entries.windows(2) {
        let (entry, next) = (pair[0], pair[1]);
        // Compute size
        let stored_size = next.file_offset() - entry.file_offset() - entry.padding();
        let virtual_size = next.virtual_offset() - entry.virtual_offset();
        // Push chunk
        data.chunks.push(TTPF9Chunk {
            file_offset: entry.file_offset(),
            stored_size,
            virtual_offset: entry.virtual_offset(),
            virtual_size,
            codec: entry.codec(),
        })
    }

    // Align to 0x100
    data.file.align_position(0x100)?;

    // Read entries
    let index_header = data.file.read_struct::<TTPF9IndexHeader>()?;
    let entries = data.file.read_vec::<TTPF9IndexEntry>(index_header.entry_count as usize)?;
    let hashes = data.file.read_vec::<u64>(index_header.entry_count as usize)?;
    data.entries = hashes.into_iter().zip(entries).collect();

    // Create image assets
    for (&hash, &entry) in data.entries.iter() {
        let index = data.assets.len();
        data.assets.push(image_asset(path, hash, entry)?);
        push_image(hash, index);
    }

    Ok(data)
}
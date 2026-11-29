use crate::prelude::*;
use flate2::read::ZlibDecoder;
use crate::assets::{CompressionMethod, VideoAsset, VideoFormat};
pub struct Alignment;

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct RPF9Header {
    pub magic: u32, // 'RPF9', big endian
    pub toc_size: u32,
    pub toc_field_b: u32,
    pub names_size: u32,
    pub toc_hash: u64, // big endian
    pub const_18: u32,
    pub const_1c: u32,
    pub unk_a: u16,
    pub unk_b: u16,
    pub entry_count: u32,
    pub key_id: u32,
    pub flags: u32,
    pub const_30: u32,
    pub reserved: [u8; 12],
}
impl RPF9Header {
    pub fn data_start(&self) -> u64 {
        let toc_size = self.toc_size as u64;
        (size_of::<RPF9Header>() as u64 + toc_size + 15) & !15
    }
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Bink2Header {
    pub magic: [u8; 3], // 'KB2'
    pub revision: u8, // a-z
    pub size: u32,
    pub frame_count: u32,
    pub highest_frame_size: u32,
    pub frame_count2: u32, // Should always be equal to `frame_count`
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_denom: u32,
}
impl Bink2Header {
    pub fn size(&self) -> u64 {
        self.size as u64 + 8
    }
    pub fn valid(&self, buf_len: u64) -> bool {
        self.magic == [b'K', b'B', b'2'] && self.revision.is_ascii_lowercase() &&
            self.size() >= 0x400  && self.size() <= buf_len &&
            self.frame_count == self.frame_count2 &&
            self.frame_count > 0 && self.frame_count <= 500000 &&
            self.width  >= 64 && self.width  <= 8192 &&
            self.height >= 64 && self.height <= 8192 &&
            self.frame_rate > 0 && self.frame_denom > 0
    }
}

pub fn load_rpf9(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut file = File::open(path)?;

    // Read header
    let header = file.read_struct::<RPF9Header>()?;

    // Validate magic
    if !(header.magic as u32).eq(&0x52504639) { return Err(BonnieError::Unsupported("Invalid RPF9 magic".to_string())) }

    // Skip the TOC for now and align to 16 bytes.
    let data_start = Alignment::align(size_of::<RPF9Header>() as u64 + header.toc_size as u64, 16);
    file.seek(SeekFrom::Start(data_start))?;

    // Without the TOC we can't parse entries properly with names,
    // offsets, compressed/uncompressed sizes, etc.
    // For now, we manually parse them by iterating 16 byte chunks,
    // checking for valid entries, and skipping over anything else.
    Ok(scan_entries(&path.to_path_buf(), &mut file)?)
}

/// Manually walk through the file buffer to find entries.
pub fn scan_entries(path: &PathBuf, file: &mut File) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    // Scan for assets in 16-byte increments.
    // TODO: Doing this repeatedly when some archives reach 70+ GB is terribly inefficient.
    // TODO: We should really find a more efficient method (Ideally proper TOC parsing)

    // Read until we either hit a valid entry or reach the end of the file
    let file_len = file.buffer_size()?;
    let mut offset = file.stream_position()?;
    while offset < file_len {
        let head = file.read_array_at::<u8>(offset, 4)?;
        let remaining = file_len - offset;

        // ZLib compressed data
        if head[0] == 0x78 &&
            matches!(head[1], 0x01 | 0x5E | 0x9C | 0xDA) &&
            ((head[0] as u16) << 8 | head[1] as u16) % 31 == 0
        {
            // if let Ok((decompressed, consumed)) = inflate_zlib_stream(&head)
            // {
            //     // Push as raw file asset for now.
            //     // TODO: Implement proper asset types based on the data.
            //     assets.push(
            //         Asset {
            //             name: format!("asset_{}", offset.to_string()),
            //             status: AssetStatus::LOADED,
            //             location: Location {
            //                 path: path.clone(),
            //                 offset,
            //                 size: consumed as u64,
            //             },
            //             kind: AssetKind::RawFile(RawFileAsset {
            //                 extension: "zlib".to_string(),
            //                 compression: CompressionMethod::ZLib,
            //                 decompressed_size: Some(decompressed.len() as u64),
            //             }),
            //         }
            //     );
            //
            //     offset = Alignment::align(offset + consumed as u64, 16);
            //     continue;
            // }
            // else {
            //     println!("Failed to inflate ZLib stream at offset {}", offset);
            // }
        }
        // AWC audio
        else if head.starts_with(b"ADAT")
        {
            // TODO
        }
        // Bink video
        else if head.starts_with(b"KB2")
        {
            if remaining < 0x44 { println!("Invalid Bink video at offset {}", offset); }

            // Read header
            let header = file.read_struct_at::<Bink2Header>(offset)?;

            // Ensure the data is valid
            if  header.valid(remaining)
            {
                // Push Video asset.
                assets.push(
                    Asset {
                        name: format!("video_{}", offset.to_string()),
                        status: AssetStatus::LOADED,
                        location: Location {
                            path: path.clone(),
                            offset,
                            size: header.size(),
                        },
                        kind: AssetKind::Video(VideoAsset {
                            extension: "bk2".to_string(),
                            format: VideoFormat::Bink,
                            frame_count: header.frame_count,
                            width: header.width,
                            height: header.height,
                            frame_rate: header.frame_rate,
                            frame_denom: header.frame_denom,
                        }),
                    }
                );

                // Skip to end and iterate
                offset = Alignment::align(offset + header.size(), 16);
                continue;
            }
        }

        // Skip 16 bytes and iterate
        offset += 16;
    }

    Ok(assets)
}

/// Inflate a ZLib stream and return the decompressed bytes
/// and size of the compressed stream.
fn inflate_zlib_stream(compressed: &[u8]) -> io::Result<(Vec<u8>, usize)> {
    let mut decoder = ZlibDecoder::new(compressed);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    let consumed = decoder.total_in() as usize;
    Ok((out, consumed))
}

// TODO: Move somewhere more appropriate
impl Alignment {
    pub fn align(value: u64, alignment: u64) -> u64 {
        if !Self::is_power_of_two(alignment) {
            panic!("Alignment must be a power of 2.");
        }
        (value + (alignment - 1)) & !(alignment - 1)
    }

    fn is_power_of_two(x: u64) -> bool {
        x != 0 && (x & (x - 1)) == 0
    }
}
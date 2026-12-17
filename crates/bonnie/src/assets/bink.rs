use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};
use tessera_app::{AssetStatus, Settings};
use crate::asset::{Asset, AssetKind, Location, NameHash};
use crate::asset_manager::AssetDefinition;
use crate::name_db_manager::NameDBPackageType;
use crate::prelude::{BonnieError, BonnieResult, SeekReadExt};
use crate::prelude::rpf9_support::TOCEntry;

#[derive(Debug, Default)]
pub struct BinkAsset {
    pub frame_count: u32,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_denom: u32,
}

pub static BINK_DEFINITION: AssetDefinition = AssetDefinition {
    export: export_bink,
};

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
    pub fn valid(&self, file: &mut File, offset: u64) -> bool {
        let remaining = file.metadata().unwrap().len() - offset;
        self.magic == [b'K', b'B', b'2'] && self.revision.is_ascii_lowercase() &&
            self.size() >= 0x400  && self.size() <= remaining &&
            self.frame_count == self.frame_count2 &&
            self.frame_count > 0 && self.frame_count <= 500000 &&
            self.width  >= 64 && self.width  <= 8192 &&
            self.height >= 64 && self.height <= 8192 &&
            self.frame_rate > 0 && self.frame_denom > 0
    }
}

pub fn bink2_asset(file: &mut File, path: &Path, entry: &mut TOCEntry) -> BonnieResult<Asset> {
    // Read header
    let header = file.read_struct_at::<Bink2Header>(entry.file_offset.unwrap())?;

    // Ensure the data is valid
    if header.valid(file, entry.file_offset.unwrap())
    {
        // Push Video asset.
        Ok(Asset {
            name: NameHash::new(
                "Video",
                entry.name_hash.unwrap(),
                NameDBPackageType::RAGE9
            ),
            status: AssetStatus::LOADED,
            location: Location {
                path: PathBuf::from(path),
                offset: entry.file_offset.unwrap(),
                size: header.size(),
                decompressed_size: None,
                chunks: None,
                virtual_size: None,
            },
            kind: AssetKind::Bink(BinkAsset {
                frame_count: header.frame_count,
                width: header.width,
                height: header.height,
                frame_rate: header.frame_rate,
                frame_denom: header.frame_denom,
            }),
        })
    }
    else { Err(BonnieError::invalid("Invalid Bink2 data")) }
}

// Export a Bink2 asset (Assumes `.bk2` extension is present in asset name)
pub fn export_bink(asset: &Asset, _: &Settings, destination: &Path) -> BonnieResult<()> {
    let dest = destination.join(&asset.name.string);
    fs::create_dir_all(&dest.parent().unwrap())?;
    fs::write(dest, asset.location.read_location(false)?)?;
    Ok(())
}
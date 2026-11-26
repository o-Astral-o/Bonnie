use crate::prelude::*;

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct RPF9Header {
    pub magic: u32, // 'RPF9', big endian
    pub toc_end: u32,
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

pub fn load_rpf9(path: &Path) -> BonnieResult<Vec<Asset>> {
    let mut assets = Vec::new();

    let mut file = File::open(path)?;
    let header = file.read_struct_at::<RPF9Header>(0)?;

    println!("Loading RPF9 package: {:?}", path);

    Ok(assets)
}
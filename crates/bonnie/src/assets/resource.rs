use std::io::Cursor;
use crate::prelude::SeekReadExt;
use crate::utility::error::{BonnieError, BonnieResult};

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct PgArray
{
    pub elements: u64,
    pub count: u16,
    pub capacity: u16,
    pad: u32
}
impl PgArray {
    pub fn read_elements<T: Copy + 'static>(
        &self,
        reader: &mut Cursor<Vec<u8>>,
        virt: u64,
    ) -> BonnieResult<Vec<T>> {
        let mut out: Vec<T> = vec![];

        let pos = resolve_offset(reader, virt, self.elements)?;
        for address in reader.read_array_at::<u64>(pos, self.count as usize)? {

            let add = resolve_offset(reader, virt, address)?;
            out.push(reader.read_struct_at::<T>(add)?);
        }

        Ok(out)
    }
}

pub fn read_struct_at<T: Copy + 'static>(reader: &mut Cursor<Vec<u8>>, virt: u64, ptr: u64) -> BonnieResult<T> {
    let pos = resolve_offset(reader, virt, ptr)?;
    Ok(reader.read_struct_at::<T>(pos)?)
}

pub fn read_array_at<T: Copy + 'static>(reader: &mut Cursor<Vec<u8>>, virt: u64, ptr: u64, count: usize) -> BonnieResult<Vec<T>> {
    let pos = resolve_offset(reader, virt, ptr)?;
    Ok(reader.read_array_at::<T>(pos, count)?)
}

pub fn resolve_offset(reader: &mut Cursor<Vec<u8>>, virt: u64, ptr: u64) -> BonnieResult<u64> {
    let off = ptr & 0x0FFF_FFFF;
    let phys = reader.get_ref().len() as u64 - virt;
    let pos = match ptr & !0x0FFF_FFFF {
        0x5000_0000 if off < virt => off,
        0x6000_0000 if off < phys => virt + off,
        _ => {
            return Err(BonnieError::InvalidData(
                format!("bad resource pointer {ptr:#x}")
            ))
        }
    };
    Ok(pos)
}
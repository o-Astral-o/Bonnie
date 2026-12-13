use std::sync::OnceLock;
use crate::prelude::*;
use flate2::read::ZlibDecoder;
use flate2::read::DeflateDecoder;
use notorious_lib::Notorious;
use crate::asset::{Chunk, CompressionMethod};
use crate::assets::bink::bink2_asset;
use crate::assets::drawable::drawable_asset;
use crate::assets::drawable_dict::{drawable_dict_asset};
use crate::name_db_manager::NameDBPackageType::RAGE9;
use crate::name_db_manager::resolve_name64;
use crate::packages::rpf::rpf_support::AssetType;

pub struct Alignment;

static NOTORIOUS: OnceLock<Result<Notorious, String>> = OnceLock::new();
fn notorious() -> Result<&'static Notorious, &'static str> {
    NOTORIOUS
        .get_or_init(|| Notorious::load().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(String::as_str)
}

pub struct RPFData {
    // File data
    pub path: PathBuf,
    pub file: File,
    pub file_len: u64,
    // Asset data
    pub assets: Vec<Asset>,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct RPF9Header {
    pub magic: u32, // 'RPF9', big endian
    pub total_toc_end: u32,
    pub primary_toc_end: u32,
    pub names_size: u32,
    pub toc_hash: u64, // big endian
    pub unk0: u16,
    pub sel_row_count: u16,
    pub sel_payload_len: u32,
    pub total_cols: u16,
    pub secondary_cols: u16,
    pub entry_count: u32,
    pub key_id: u32,
    pub index_width: u8,
    pub flags: u8,
    pub unk1: u8,
    pub unk2: u8,
    pub sel_tail_len: u32,
    pad: [u8; 12],
}
impl RPF9Header {
    pub fn align_sections(&self) -> bool {
        self.flags & 1 != 0
    }
}

pub struct TOCData {
    pub primary_cols: u64,
    pub secondary_cols: u64,
    pub index_width: u64,
    pub primary_index_start: u64,
    pub primary_data_start: u64,
    pub primary_data_end: u64,
    pub secondary_index_start: u64,
    pub secondary_data_start: u64,
    pub secondary_data_end: u64,
}
impl TOCData {
    // Finds a column by its type hash and returns ColumnRef. Returns None if the column is not found.
    fn find(&self, columns: &[Column], type_hash: u64) -> BonnieResult<Option<ColumnRef>> {
        let Some(i) = columns.iter().position(|c| { c.type_hash } == type_hash) else { return Ok(None) };
        let column = columns[i];
        let primary = (i as u64) < self.primary_cols;
        let col_ref = ColumnRef {
            idx_off:       if primary { self.primary_index_start } else { self.secondary_index_start },
            cols_in_group: if primary { self.primary_cols } else { self.secondary_cols },
            col:           if primary { i as u64 } else { i as u64 - self.primary_cols },
            data_start:    if primary { self.primary_data_start } else { self.secondary_data_start },
            data_offset: column.offset as u64, count: column.count as u64, element_size: column.element_size as u64,
        };
        let data_end = if primary { self.primary_data_end } else { self.secondary_data_end };
        if col_ref.data_start + col_ref.data_offset + col_ref.count * col_ref.element_size > data_end {
            return Err(BonnieError::invalid("column runs past its section"));
        }
        Ok(Some(col_ref))
    }
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct SelectionRow
{
    pub kind: u16,
    pub flags: u16,
    pub offset: u32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Column
{
    pub type_hash: u64,
    pub count: u32,
    pub offset: u32,
    pub element_size: u16,
    pub flags: u16,
    pad: u32,
}

#[derive(Clone, Copy)]
struct ColumnRef {
    idx_off: u64,
    cols_in_group: u64,
    col: u64,
    data_start: u64,
    data_offset: u64,
    count: u64,
    element_size: u64
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct BinaryEntry {
    pub packed_offset: u64,
    pub stored_blocks: u64,
    pub packed_size: u64
}
impl BinaryEntry {
    pub fn file_offset(&self) -> u64 { (self.packed_offset & 0xF_FFFF_FFFF) * 16 }
    pub fn ext_id(&self) -> u8 { (self.packed_offset >> 40) as u8 }
    pub fn comp_type(&self) -> u8 { (self.packed_offset >> 48) as u8 }
    pub fn stored_size(&self) -> u64 { self.stored_blocks * 16 }
    pub fn uncompressed_size(&self) -> u64 { self.packed_size & 0xFFF_FFFF_FFFF }
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ResourceEntry {
    pub virt: u32,
    pub phys: u32,
    pub stored_blocks: u32,
    pub offset_blocks: u32,
    pub code: u8,
    pub comp_type: u8,
    pad: [u8; 2]
}
impl ResourceEntry {
    pub fn file_offset(&self) -> u64 { self.offset_blocks as u64 * 16 }
    pub fn stored_size(&self) -> u64 { self.stored_blocks as u64 * 16 }
    pub fn virtual_size(&self) -> u64 { (self.virt & 0x7FFF_FFF0) as u64 }
    pub fn physical_size(&self) -> u64 { (self.phys & 0xFFFF_FFF0) as u64 }
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ChunkDesc {
    pub table_offset: u32,
    pub count: u16,
    pub record_size: u8,
    pub format: u8
}

#[derive(Debug, Default)]
pub struct TOCEntry {
    pub index: u32,
    pub name_hash: Option<u64>,
    pub ext_or_key: Option<u32>,
    pub secondary_hash: Option<u64>,
    pub file_offset: Option<u64>,
    pub stored_size: Option<u64>,
    pub uncompressed_size: Option<u64>,
    pub ext_id: Option<u8>,
    pub comp_type: Option<u8>,
    pub virtual_size: Option<u64>,
    pub resource_code: Option<u8>,
    pub chunks: Option<Vec<Chunk>>,
    pub encrypted: bool,
    pub asset_type: AssetType,
}
impl TOCEntry {
    // Creates a virtual reader from the entry offset, decompressing if necessary.
    pub fn create_virtual_reader(&self, file: &mut File) -> BonnieResult<Cursor<Vec<u8>>> {
        let mut buffer = Vec::with_capacity(self.virtual_size.unwrap() as usize);
        for chunk in self.chunks.as_ref().unwrap() {
            let raw = file.read_array_at::<u8>(self.file_offset.unwrap() + chunk.offset, chunk.size as usize)?;
            match chunk.compression {
                CompressionMethod::ZLib => { ZlibDecoder::new(raw.as_slice()).read_to_end(&mut buffer)?; }
                CompressionMethod::None => buffer.extend_from_slice(&raw),
            }
        }
        Ok(Cursor::new(buffer))
    }
}

// Parse RPF9 file
pub fn load_rpf9(path: &Path) -> BonnieResult<RPFData> {
    // Initialize RPFData
    let mut data = RPFData {
        path: path.to_path_buf(),
        file: File::open(path)?,
        file_len: path.metadata()?.len(),
        assets: Vec::new(),
    };

    // Traverse root archive
    let mut entries = parse_rpf9_archive(&mut data, 0)?;

    // Create assets from gathered entries
    for entry in entries.iter_mut() {
        // Resolve name from hash TODO: different prefix per asset type?
        let name = resolve_name64("asset", &RAGE9, entry.name_hash.unwrap());

        // Create assets for known types
        match entry.asset_type {
            AssetType::Drawable => {
                data.assets.push(drawable_asset(&mut data.file, path, name, entry)?);
                continue;
            }
            AssetType::DrawableDict => {
                data.assets.push(drawable_dict_asset(&mut data.file, path, name, entry)?);
                continue;
            }
            AssetType::Bink => {
                data.assets.push(bink2_asset(&mut data.file, path, name, entry)?);
                continue;
            }
            _ => {}
        }

        // Else, push as raw file asset for now
        // let extension = entry.asset_type.extension();
        // data.assets.push(Asset {
        //     name: name.clone(),
        //     status: AssetStatus::LOADED,
        //     location: Location {
        //         path: path.to_path_buf(),
        //         offset: entry.file_offset.unwrap(),
        //         size: entry.stored_size.unwrap(),
        //         decompressed_size: entry.uncompressed_size,
        //         chunks: entry.chunks.clone(),
        //         virtual_size: entry.virtual_size
        //     },
        //     kind: entry.asset_type.kind(extension),
        // });
    }

    Ok(data)
}
// Parse RPF9 archive (Recursive)
pub fn parse_rpf9_archive(data: &mut RPFData, offset: u64) -> BonnieResult<Vec<TOCEntry>> {
    // Set reader position
    data.file.seek(SeekFrom::Start(offset))?;

    // Read header
    let header = data.file.read_struct::<RPF9Header>()?;

    // Validate magic
    if !(header.magic as u32).eq(&0x52504639) { return Err(BonnieError::Unsupported("Invalid RPF9 magic".to_string())) }

    // Unpack TOC
    let packed = data.file.read_array_at::<u8>(offset, header.total_toc_end as usize)?;
    let unpacked = notorious()?.unpack(&packed).unwrap();

    // TODO: TEMP, Remove
    // fs::write("toc.bin", unpacked.as_slice())?;

    // Create reader
    let mut reader = Cursor::new(unpacked.as_slice());

    // Skip header
    reader.seek(SeekFrom::Start(0x40))?;

    // Parse selection table TODO: We may not even need this, but we'll keep it for now as we still want the reader to traverse past the data
    let table_start = Alignment::align(reader.stream_position()?, if header.align_sections() { 16 } else { 4 });
    let _rows = reader.read_array_at::<SelectionRow>(table_start, header.sel_row_count as usize)?;
    let payload_start = Alignment::align(reader.stream_position()?, if header.align_sections() { 16 } else { 8 });
    let _payload = reader.read_array_at::<u8>(payload_start, header.sel_payload_len as usize)?;
    let columns_start = Alignment::align(reader.stream_position()?, if header.align_sections() { 16 } else { 8 });
    let columns = reader.read_array_at::<Column>(columns_start, header.total_cols as usize)?;

    // Build TOC data
    let primary_cols = (header.total_cols - header.secondary_cols) as u64;
    let primary_index_start = Alignment::align(reader.stream_position()?, header.index_width as u64);
    let primary_data_start = Alignment::align(primary_index_start + header.entry_count as u64 * primary_cols * header.index_width as u64, 8);
    let secondary_index_start = Alignment::align(header.primary_toc_end as u64, header.index_width as u64);
    let secondary_data_start = Alignment::align(secondary_index_start + header.entry_count as u64 * header.secondary_cols as u64 * header.index_width as u64, 8);
    let toc_data = TOCData {
        primary_cols,
        secondary_cols: header.secondary_cols as u64,
        index_width: header.index_width as u64,
        primary_index_start,
        primary_data_start,
        primary_data_end: header.primary_toc_end as u64,
        secondary_index_start,
        secondary_data_start,
        secondary_data_end: header.total_toc_end as u64,
    };

    // Find relevant columns
    let binary = toc_data.find(&columns, 0x33F70DFAF2C50989)?;
    let name_hash = toc_data.find(&columns, 0x73BCB72DCE74F11F)?;
    let ext_or_key = toc_data.find(&columns, 0xB7076B6245D35FB5)?;
    let secondary_hash = toc_data.find(&columns, 0xB6F5BDB2C66DA2E9)?;
    let resource = toc_data.find(&columns, 0xBA180AFB232D1B4B)?;
    let chunk_desc = toc_data.find(&columns, 0xE0C12D7A5D4884C5)?;
    let encrypted = toc_data.find(&columns, 0x286030A358A789FB)?;

    // Parse entries
    let mut entries = Vec::new();
    for i in 0..header.entry_count {
        let mut entry = TOCEntry {
            index: i,
            ..Default::default()
        };

        // Parse global info (Most entries should at least have these 3)
        entry.name_hash = read_cell::<u64>(&mut reader, toc_data.index_width, name_hash, i as u64)?;
        entry.ext_or_key = read_cell::<u32>(&mut reader, toc_data.index_width, ext_or_key, i as u64)?;
        entry.secondary_hash = read_cell::<u64>(&mut reader, toc_data.index_width, secondary_hash, i as u64)?;

        // Parse binary or resource entry (Should be either/or)
        if let Some(be) = read_cell::<BinaryEntry>(&mut reader, toc_data.index_width, binary, i as u64)? {
            entry.file_offset = Some(offset + be.file_offset());
            entry.stored_size = Some(be.stored_size());
            entry.uncompressed_size = Some(be.uncompressed_size());
            entry.ext_id = Some(be.ext_id());
            entry.comp_type = Some(be.comp_type());
        }
        if let Some(re) = read_cell::<ResourceEntry>(&mut reader, toc_data.index_width, resource, i as u64)? {
            entry.file_offset = Some(offset + re.file_offset());
            entry.stored_size = Some(re.stored_size());
            entry.uncompressed_size = Some(re.virtual_size() + re.physical_size());
            entry.virtual_size = Some(re.virtual_size());
            entry.resource_code = Some(re.code);
            entry.comp_type = Some(re.comp_type);
        }

        // Parse chunk data if present
        if let Some(pos) = cell_pos(&mut reader, toc_data.index_width, chunk_desc, i as u64)? {
            let desc = reader.read_struct_at::<ChunkDesc>(pos)?;
            let records = reader.read_array_at::<u64>(pos + desc.table_offset as u64, desc.count as usize)?;
            let base = if entry.resource_code.is_some() { 16 } else { 0 };
            entry.chunks = Some(parse_chunks(desc.format, &records, base)?);
        }

        // Is cell encrypted?
        entry.encrypted = cell_pos(&mut reader, toc_data.index_width, encrypted, i as u64)?.is_some();

        // Ensure we have a valid offset (Some don't for some reason) TODO: Investigate
        if entry.file_offset.is_none() { continue; }

        // Classify asset type
        let head = match entry.resource_code.is_none() && !entry.encrypted {
            true => Some(read_head(&mut data.file, entry.file_offset.unwrap(), &entry)?),
            false => None,
        };
        entry.asset_type = classify(&entry, head.as_deref());

        // If child-archive, traverse & exclude entry
        if entry.asset_type == AssetType::Archive {
            entries.append(&mut parse_rpf9_archive(data, entry.file_offset.unwrap())?);
            continue;
        }

        // Else, push entry
        entries.push(entry);
    }

    Ok(entries)
}

// Read first 256 bytes of entry with compression accounted for (Used for asset type identification)
pub fn read_head(file: &mut File, at: u64, entry: &TOCEntry) -> BonnieResult<Vec<u8>> {
    let mut head = Vec::new();
    let stored = entry.stored_size.unwrap_or(0);
    match (&entry.chunks, entry.comp_type) {
        (Some(chunks), _) => {
            let c = chunks[0];
            let raw = file.read_array_at::<u8>(at + c.offset, c.size as usize)?;
            match c.compression {
                CompressionMethod::ZLib => { ZlibDecoder::new(raw.as_slice()).take(256).read_to_end(&mut head)?; }
                CompressionMethod::None => head.extend_from_slice(&raw[..raw.len().min(256)]),
            }
        }
        (None, Some(1)) => {
            file.seek(SeekFrom::Start(at))?;
            DeflateDecoder::new((&mut *file).take(stored)).take(256).read_to_end(&mut head)?;
        }
        _ => head = file.read_array_at::<u8>(at, stored.min(256) as usize)?,
    }
    Ok(head)
}

// Read a given struct from a column's cell
fn read_cell<T: Copy + 'static>(reader: &mut Cursor<&[u8]>, width: u64, col: Option<ColumnRef>, entry: u64) -> BonnieResult<Option<T>> {
    let Some(col) = col else { return Ok(None) };
    if size_of::<T>() as u64 != col.element_size { return Err(BonnieError::invalid("element_size mismatch")); }
    let Some(slot) = read_slot(reader, width, &col, entry)? else { return Ok(None) };
    Ok(Some(reader.read_struct_at::<T>(col.data_start + col.data_offset + slot * col.element_size)?))
}
fn cell_pos(reader: &mut Cursor<&[u8]>, width: u64, col: Option<ColumnRef>, entry: u64) -> BonnieResult<Option<u64>> {
    let Some(col) = col else { return Ok(None) };
    let Some(slot) = read_slot(reader, width, &col, entry)? else { return Ok(None) };
    Ok(Some(col.data_start + col.data_offset + slot * col.element_size))
}
fn read_slot(reader: &mut Cursor<&[u8]>, width: u64, col: &ColumnRef, entry: u64) -> BonnieResult<Option<u64>> {
    let pos = col.idx_off + (entry * col.cols_in_group + col.col) * width;
    let slot = match width {
        1 => reader.read_struct_at::<u8>(pos)? as u64,
        2 => reader.read_struct_at::<u16>(pos)? as u64,
        _ => reader.read_struct_at::<u32>(pos)? as u64,
    };
    if slot == (1u64 << (width * 8)) - 1 { return Ok(None); } // all bits set = no value
    if slot >= col.count { return Err(BonnieError::invalid("slot out of range")); }
    Ok(Some(slot))
}

// Parse packed u64 chunk record
fn parse_chunks(format: u8, records: &[u64], base: u64) -> BonnieResult<Vec<Chunk>> {
    let mut next = base;
    records.iter().map(|&r| {
        let (offset, size, out, method) = match format {
            2 => { let span = ((r >> 32) & 0xFF_FFFF) * 16; let at = next; next += span;
                (at, span - ((r >> 58) & 0xF), (r & 0xFFFF_FFFF) * 16, r >> 62) }
            4 => { let span = (r >> 24) & 0xFF_FFFF; let at = next; next += span;
                (at, span - ((r >> 52) & 0xF), r & 0xFF_FFFF, r >> 56) }
            3 => (base + ((r >> 32) & 0xFFF_FFFF) * 16, 0x10000 - ((r >> 16) & 0xFFFF), 0x10000 - (r & 0xFFFF), r >> 60),
            _ => return Err(BonnieError::unsupported(format!("chunk table format {format}"))),
        };

        Ok(Chunk {
            offset,
            size: size as u32,
            out,
            compression: match method {
                3 => CompressionMethod::ZLib,
                _ => CompressionMethod::None,
            }
        })
    }).collect()
}

// Classify asset type
fn classify(entry: &TOCEntry, head: Option<&[u8]>) -> AssetType {
    if let Some(code) = entry.resource_code { return asset_type_from_code(code); }
    let ext = entry.ext_id.map_or(AssetType::Unknown, asset_type_from_id);
    match head.map(AssetType::from_magic) {
        Some(t) if t != AssetType::Unknown => t,
        _ => ext,
    }
}
fn asset_type_from_code(code: u8) -> AssetType {
    match code {
        2 => AssetType::Drawable,
        3 => AssetType::Fragment,
        4 => AssetType::DrawableDict,
        5 => AssetType::TextureDict,
        6 => AssetType::Bounds,
        15..=17 => AssetType::BVH,
        67 => AssetType::ClipDict,
        72 => AssetType::ParticleFX,
        73 => AssetType::MapData,
        74 => AssetType::MapTypes,
        78 => AssetType::CutsceneAnim,
        79 | 100 | 115 => AssetType::Navmesh,
        87 => AssetType::AnimScene,
        88 => AssetType::SecondaryMotion,
        89 => AssetType::Script,
        108 => AssetType::Gestures,
        111 => AssetType::TextTable,
        _ => AssetType::Unknown,
    }
}
fn asset_type_from_id(ext: u8) -> AssetType {
    match ext {
        0 => AssetType::Archive,
        11 | 93 | 94 => AssetType::PSO,
        64 => AssetType::MoveNetwork,
        66 => AssetType::GFX,
        105 => AssetType::PAMH,
        _ => AssetType::Unknown
    }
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
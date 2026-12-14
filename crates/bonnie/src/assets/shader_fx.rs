use std::io::Cursor;
use porter_model::{Material, MaterialTexture, MaterialUsage};
use crate::asset_manager::AssetManager;
use crate::assets::resource::{read_struct_at, read_array_at};
use crate::name_db_manager::NameDBPackageType::{JOAAT, RAGE9};
use crate::name_db_manager::{resolve_name32, resolve_name64};
use crate::prelude::{BonnieResult};
use crate::session::pull_image;

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ShaderFx {
    pub name_hash: u32,
    pub preset: u32,
    pub parameters: u64,
    pub texture_refs: u64,
    pub unknown_params: u64,
    pub param_infos: u64,
    unk: [u8; 0x10],
    unk1: u8,
    pub render_bucket: u8,
    pub param_data_size: u16,
    pub render_bucket_mask: u16,
    pad: u16,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ShaderHeader {
    pub num_buffers: u8,
    pub num_textures: u8,
    pub unk_count: u8,
    pub num_samplers: u8,
    pub num_params: u8,
    unk: [u8; 2],
    pub multiplier: u8,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ParamInfo {
    pub semantic_hash: u32,
    pub unk: u32 // Some kind of index?
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TextureParam {
    pub unk: [u8; 0x30],
    pub nodes_offset: u64,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TextureIdNode {
    pub packed: u64, // Packed kind and next node offset
    pub value: u64,
}
impl TextureIdNode {
    pub fn kind(&self) -> u8 { (self.packed & 7) as u8 }
    pub fn next(&self) -> u64 { self.packed & !7u64 }
}

// Translate ShaderFx to porter-lib Material.
pub fn translate_shader_fx(reader: &mut Cursor<Vec<u8>>, virt: u64, shader: &ShaderFx, name: String) -> BonnieResult<Material> {
    // Create new porter-lib Material with hashed name
    let mut material = Material::new(name);
    material.shader = resolve_name32("Shader", &JOAAT, shader.name_hash);

    // Read layout (8-byte header followed by texture `ParamInfo` array)
    let head = read_struct_at::<ShaderHeader>(reader, virt, shader.param_infos)?;
    let infos = read_array_at::<ParamInfo>(reader, virt, shader.param_infos + 8, head.num_textures as usize)?;

    // Read texture pointer array
    for (t_idx, t_ptr) in read_array_at::<u64>(reader, virt, shader.texture_refs, head.num_textures as usize)?.iter().enumerate() {
        // Skip if null pointer
        if *t_ptr == 0 { continue; }

        // Read parameter
        let tex_param = read_struct_at::<TextureParam>(reader, virt, *t_ptr)?;

        // Resolve texture & semantic name
        let (name_hash, hash_kind) = resolve_texture_hash(reader, virt, tex_param.nodes_offset)?;
        let name = match hash_kind {
            // 64-bit Rage9 Hash
            5 => {
                resolve_name64("Image", &RAGE9, name_hash)
            }
            // 32-bit JOOAT Hash
            6 => {
                resolve_name32("Image", &JOAAT, name_hash as u32)
            }
            _ => {
                unreachable!()
            }
        };
        let semantic = resolve_name32("Semantic", &JOAAT, infos[t_idx].semantic_hash);

        // Create & push porter-lib texture
        material.textures.push(
            MaterialTexture::new(name)
                .with_usage(slot_usage(infos[t_idx].semantic_hash))
                .with_alias(semantic)
                .with_hash(name_hash)
        );
    }

    Ok(material)
}

// // Resolve texture name by walking `TextureIdNode` array. TODO: Not sure why it's a node tree, should probably revisit
// pub fn resolve_texture_name(reader: &mut Cursor<Vec<u8>>, virt: u64, offset: u64) -> BonnieResult<String> {
//     let mut current = offset & !7u64;
//     while current != 0 {
//         let id_node = read_struct_at::<TextureIdNode>(reader, virt, current)?;
//         match id_node.kind() {
//             // 64-bit Rage9 Hash
//             5 => {
//                 return Ok(resolve_name64("Image", &RAGE9, id_node.value));
//             }
//             // 32-bit JOOAT Hash
//             6 => {
//                 return Ok(resolve_name32("Image", &JOAAT, id_node.value as u32));
//             }
//             _ => {}
//         }
//         current = id_node.next();
//     }
//     // We should never reach here
//     unreachable!()
// }

// Resolve texture hash by walking `TextureIdNode` array. TODO: Not sure why it's a node tree, should probably revisit
pub fn resolve_texture_hash(reader: &mut Cursor<Vec<u8>>, virt: u64, offset: u64) -> BonnieResult<(u64, u8)> {
    let mut current = offset & !7u64;
    while current != 0 {
        let id_node = read_struct_at::<TextureIdNode>(reader, virt, current)?;
        match id_node.kind() {
            // 64-bit Rage9 Hash
            5 |
            // 32-bit JOOAT Hash
            6 => {
                return Ok((id_node.value, id_node.kind()));
            }
            _ => {}
        }
        current = id_node.next();
    }
    // We should never reach here
    unreachable!()
}

// Infer texture usage by hash TODO: Maybe do more generic binding based off semantic name? Depends how many semantics there are
fn slot_usage(h: u32) -> MaterialUsage {
    match h {
        0xC8E8C282 | 0x7485DAFB | 0x0DF47048 => MaterialUsage::Albedo,
        0x1E77BF4C | 0x84C69350 | 0x58B6E707 => MaterialUsage::Normal,
        0x8E0D63EE => MaterialUsage::Emissive,
        _ => MaterialUsage::Unknown,
    }
}
use std::collections::HashSet;
use std::fs;
use std::fs::File;
use std::io::Cursor;
use std::path::Path;
use porter_math::{Vector2, Vector3};
use porter_model::{Face, FaceBuffer, Mesh, Model, VertexBuffer, VertexColor};
use porter_texture::Image;
use tessera_app::{AssetStatus, Settings};
use crate::asset::{Asset, Location, NameHash};
use crate::asset::AssetKind;
use crate::asset_manager::{write_model, AssetDefinition};
use crate::assets::image::{save_image, translate_image};
use crate::assets::resource::{read_struct_at, resolve_offset, PgArray};
use crate::assets::shader_fx::{translate_shader_fx, ShaderFx};
use crate::name_db_manager::NameDBPackageType::RAGE9;
use crate::name_db_manager::resolve_name64;
use crate::prelude::{BonnieResult, SeekReadExt, StringPathExt};
use crate::prelude::rpf9_support::{read_head, TOCEntry};
use crate::asset_library;

#[derive(Debug, Default)]
pub struct DrawableAsset {
    pub num_lods: u32,
}

pub static DRAWABLE_DEFINITION: AssetDefinition = AssetDefinition {
    export: export_drawable,
};

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Drawable {
    pub vtable: u64,
    pub page_map: u64,
    pub shader_group: u64,
    pub skeleton: u64,
    pub bsphere: [f32; 4],
    pub aabb_min: [f32; 4],
    pub aabb_max: [f32; 4],
    pub lod_offsets: [u64; 4], // Highest -> Lowest
    pub lod_distances: [f32; 4],
    unk: [u8; 0x28],
    pub name: u64,
    unk1: [u8; 0x30], // u64 offset, then a count?
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct DrawableModel {
    pub vtable: u64,
    pub geometries: PgArray,
    pub aabbs: u64,
    pub shader_map: u64,
    pub unk_offset: u64,
    pub flags: u16,
    pub unk: [u8; 4],
    pub geometry_count: u16,
    pad: u64
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub vtable: u64,
    pub vertex_buffer: u64,
    pub unk_offsets: [u64; 6],
    pub mesh_info: u64,
    pad: u64,
}
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct GpuBuffer {
    pub vtable: u64,
    pub elem_count: u32,
    pub elem_size: u16,
    pub kind: u16,
    pub flags: u32,
    pub unk0: [u8; 4],
    pub data: u64,
    pub unk1: [u8; 8],
    pub view_desc: u64,
    pub unk2: [u8; 0x10],
    pub layout: u64,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct VertexLayout {
    pub slot_offset: [u32; 48],
    pub unk0: [u8; 0x10],
    pub slot_stride: [u8; 48],
    pub unk1: [u8; 0x38],
    pub packed: u32,
    pad: u32
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct VertexDataHeader {
    pub descriptors: [u32; 23],
    pub unk: u32,
    pub q_base: [f32; 3],
    pub axis_code: u32,
    pub q_scale: [f32; 3],
    pub unk_float: f32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct MeshInfo {
    pub index_buffer: u64,
    pub meshlet_count: u16,
    pub triangle_count: u16,
    pub vertex_ref_count: u32, // count = value >> 8
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct MeshletHeader {
    pub meshlet_count: u32,
    pub triangle_count: u32,
    pub vertex_ref_count: u32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Meshlet {
    pub unk0: u32,
    pub first_ref: u16,
    pub first_tri: u16,
    pub unk1: u32,
    pub unk2: u32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ShaderGroup {
    pub vtable: u64,
    pub embedded_txd: u64,
    pub shaders: PgArray,
    pad: [u8; 0x20],
}

/// (descriptor index, layout slot) for UV0, UV1, and UV2.
const UV_STREAMS: [(usize, usize); 3] = [
    (3, 28),
    (4, 29),
    (14, 30)
];

/// slot index for VC0, VC1, and VC2.
const COLOR_STREAMS: [usize; 3] = [
    24,
    25,
    26
];

// Create Drawable asset from a TOC entry.
pub fn drawable_asset(file: &mut File, path: &Path, entry: &mut TOCEntry) -> BonnieResult<Asset> {
    // Create reader & read header
    let mut reader: Cursor<Vec<u8>> = Cursor::new(read_head(file, entry.file_offset.unwrap(), entry)?);
    let head = reader.read_struct_at::<Drawable>(0)?;

    // Get LOD count
    let mut lod_count = 0;
    for lod in head.lod_offsets {
        if lod != 0 {
            lod_count += 1;
        }
    }

    // Return asset
    Ok(Asset {
        name: NameHash::new(
            "Drawable",
            entry.name_hash.unwrap(),
            RAGE9
        ),
        status: AssetStatus::LOADED,
        location: Location {
            path: path.to_path_buf(),
            offset: entry.file_offset.unwrap(),
            size: entry.stored_size.unwrap(),
            decompressed_size: entry.uncompressed_size,
            chunks: entry.chunks.clone(),
            virtual_size: entry.virtual_size
        },
        kind: AssetKind::Drawable(
            DrawableAsset {
                num_lods: lod_count
            }
        ),
    })
}

// Translate a Drawable asset into a porter-lib Model.
pub fn translate_drawable(reader: &mut Cursor<Vec<u8>>, virt: u64, offset: u64) -> BonnieResult<(String, Model)> {
    // Create porter-lib Model
    let mut model = Model::new();

    // Read Drawable struct
    let drawable = reader.read_struct_at::<Drawable>(offset)?;
    let name_offset = resolve_offset(reader, virt, drawable.name)?;

    // Grab name from drawable if not found in name-db
    let name = reader.read_null_terminated_string_at(name_offset)?;

    // Parse LODs TODO: Only LOD0 for now, add LOD support and LODs to porter-model
    let pg = read_struct_at::<PgArray>(reader, virt, drawable.lod_offsets[0])?;

    // Parse ShaderGroup & create porter-lib Materials
    let sg = read_struct_at::<ShaderGroup>(reader, virt, drawable.shader_group)?;
    for (s_idx, sh) in sg.shaders.read_elements::<ShaderFx>(reader, virt)?.iter().enumerate() {
        // As far as I can tell, we have no per-instance name for materials :(
        // TODO: Investigate further
        let material_name = format!("mtl_{}#{}", name.purge_extensions(), s_idx);
        model.materials.push(translate_shader_fx(reader, virt, &sh, material_name)?);
    }

    // Loop DrawableModels (sub-models?)
    for dr_model in pg.read_elements::<DrawableModel>(reader, virt)? {
        // Loop Geometries (surfaces?)
        for (g_idx, geom) in dr_model.geometries.read_elements::<Geometry>(reader, virt)?.iter().enumerate() {
            // Read vertex info
            let vb = read_struct_at::<GpuBuffer>(reader, virt, geom.vertex_buffer)?;
            let layout = read_struct_at::<VertexLayout>(reader, virt, vb.layout)?;
            let hdr = read_struct_at::<VertexDataHeader>(reader, virt, vb.data)?;

            // Get material index
            let mat_index = read_struct_at::<u16>(reader, virt, dr_model.shader_map + (g_idx as u64 * 2))?;

            // TODO: Some drawables use axis codes above 2, need to look into this
            if hdr.axis_code > 2 {
                continue;
            }

            // Get correct vertex order
            let order: [usize; 3] = match hdr.axis_code {
                0 => [2, 1, 0], // (z, y, x)
                1 => [2, 0, 1], // (z, x, y)
                2 => [0, 1, 2], // (x, y, z)
                _ => unreachable!(),
            };

            // Parse vertices
            let vd_base = resolve_offset(reader, virt, vb.data)?;
            let vertex_count = (layout.packed >> 10) as u64;

            // Read packed data
            let positions = reader.read_array_at::<u64>(vd_base + 0x80, vertex_count as usize)?;
            let normals = reader.read_array_at::<u32>(vd_base + layout.slot_offset[4] as u64, vertex_count as usize)?;

            // Read UVs
            let mut uv_streams: Vec<Vec<Vector2>> = Vec::new();
            for (desc, slot) in UV_STREAMS {
                let start = vd_base + (layout.slot_offset[slot] as u64);
                let mut uvs = vec![];
                match hdr.descriptors[desc] & 0xFF {
                    // Empty, skip
                    0x0 => { continue }
                    // 16-bit packed
                    0x28 => {
                        let data = reader.read_array_at::<u32>(start, vertex_count as usize)?;
                        for v in data {
                            uvs.push(Vector2::new(
                                (v as u16 as i16) as f32 / 8192.0,
                                ((v >> 16) as u16 as i16) as f32 / 8192.0,
                            ));
                        }
                        uv_streams.push(uvs);
                    },
                    // 32-bit floats
                    0x42 => {
                        uvs = reader.read_array_at::<Vector2>(start, vertex_count as usize)?;
                        uv_streams.push(uvs);
                    },
                    // Unknown
                    _ => { println!("unknown uv format: drawable={} descriptor_index={} format=0x{:02X}", name, desc, hdr.descriptors[desc] & 0xFF); },
                }
            }

            // Read colors
            let mut color_streams: Vec<Vec<VertexColor>> = Vec::new();
            for slot in COLOR_STREAMS.iter() {
                let start = vd_base + (layout.slot_offset[*slot] as u64);
                let colors = reader.read_array_at::<VertexColor>(start, vertex_count as usize)?;
                color_streams.push(colors);
            }

            // Parse vertices
            let mut vertices = VertexBuffer::with_capacity(vertex_count as usize)
                .uv_layers(uv_streams.len())
                .colors(color_streams.len())
                .build();
            for i in 0..vertex_count {
                // Create vertex
                let mut vertex = vertices.create();

                let pos = positions[i as usize];
                // Get quant offsets
                let q = [
                    (pos >> 8) & 0xFF_FFFF,                        // bytes 1..3
                    (pos & 0xFF) | (((pos >> 32) & 0xFFFF) << 8),  // byte 0 + bytes 4..5
                    pos >> 48,                                     // bytes 6..7
                ];
                // Dequantize
                let mut p = [0f32; 3];
                for k in 0..3 {
                    p[order[k]] = hdr.q_base[k] + q[k] as f32 * hdr.q_scale[k];
                }
                vertex.set_position(Vector3::new(p[0], p[1], p[2]));
                vertex.set_normal(decode_normal(hdr.descriptors[2] & 0xFF, normals[i as usize]));

                // Set UVs
                for (layer, stream) in uv_streams.iter().enumerate() {
                    vertex.set_uv(layer, stream[i as usize]);
                }
                // Set Colors
                for (layer, stream) in color_streams.iter().enumerate() {
                    vertex.set_color(layer, stream[i as usize]);
                }
            }

            // Read mesh info
            let mi = read_struct_at::<MeshInfo>(reader, virt, geom.mesh_info)?;
            let ib = read_struct_at::<GpuBuffer>(reader, virt, mi.index_buffer)?;
            let mh = read_struct_at::<MeshletHeader>(reader, virt, ib.data)?;
            let meshlet_count = (mh.meshlet_count & 0x1FFF_FFFF) as u64;
            let tri_count = mh.triangle_count as u64;
            let ref_count = mh.vertex_ref_count as u64;

            // Read meshlets (sub-surfaces?)
            let base = resolve_offset(reader, virt, ib.data)?;
            let meshlets = reader.read_array_at::<Meshlet>(base + 12, meshlet_count as usize)?;
            let tri_base = base + 12 + meshlet_count * 16;
            let refs = reader.read_array_at::<u16>(tri_base + tri_count * 4, ref_count as usize)?;

            // Parse faces
            let mut faces = FaceBuffer::new();
            for w in reader.read_array_at::<u32>(tri_base, tri_count as usize)? {
                // Get meshlet
                let m = meshlets[(w >> 21) as usize];
                // Parse indices
                let mut t = [0u32; 3];
                for k in 0..3 {
                    let local = ((w >> (7 * k)) & 0x7F) as usize;
                    let v = refs[m.first_ref as usize + local];
                    t[k] = v as u32;
                }
                // Convert CCW -> CW
                faces.push(Face::new(t[2], t[1], t[0]));
            }

            // Push Geometry as porter-lib mesh
            model.meshes.push(
                Mesh::new(faces, vertices)
                    .material(mat_index as usize)
            );
        }
    }
    model.scale(100f32); // TODO: See why vertex positions are so smol
    Ok((name, model))
}

// Export a Drawable asset as a porter-lib Model
pub fn export_drawable(asset: &Asset, settings: &Settings, destination: &Path) -> BonnieResult<()> {
    // Create reader
    let mut reader = Cursor::new(asset.location.read_location(true)?);
    let virt = asset.location.virtual_size.unwrap();

    // Translate into porter-lib Model
    let (name, model) = translate_drawable(&mut reader, virt, 0)?;

    // Prepare export destination
    let destination = destination.join(name);
    fs::create_dir_all(&destination)?;

    // Save
    write_model(&model, settings, &destination)?;

    Ok(())
}

// Attempts to find an image from the session cache & return porter-lib image
fn decode_texture(hash: u64) -> Option<Image> {
    let (store, mut texture) = asset_library::read().find_texture(hash)?;
    match translate_image(store, &mut texture) {
        Ok(image) => Some(image),
        Err(error) => {
            println!("Texture {hash:016X} failed to decode: {error}");
            None
        }
    }
}

// Collect all base color textures from a porter-lib Model for preview
// TODO: porter-lib preview takes a vec of images, one per surface/mesh
// TODO: This is fine, if all base color images decode,
// TODO: a bad one may cause the image each mesh receives to be incorrect.
// TODO: I want to eventually change the porter-lib preview to allow for better handling of this,
// TODO: then we can look into things like normal, specular, etc.
pub fn collect_model_images(model: &Model) -> Vec<Option<Image>> {
let mut result = vec![];
    for material in &model.materials {
        if let Some(base_color) = material.base_color_texture() {
            result.push(decode_texture(base_color.hash))
        }
    }
    result
}

// Exports all images linked to a porter-lib Model to the destination directory
pub fn export_model_images(
    model: &Model,
    settings: &Settings,
    destination: &Path,
) -> BonnieResult<()> {
    let mut exported = HashSet::new();

    for material in &model.materials {
        for texture in &material.textures {
            // Track exported to save on re-exporting
            if !exported.insert(texture.hash) {
                continue;
            }

            // Skip if decode fails
            let Some(mut image) = decode_texture(texture.hash) else { continue };

            save_image(
                &mut image,
                settings,
                destination,
                resolve_name64("Image", &RAGE9, texture.hash),
            )?;
        }
    }

    Ok(())
}

// Decode packed vertex normals based on format
fn decode_normal(fmt: u32, n: u32) -> Vector3 {
    match fmt {
        0x0 => Vector3::new(0.0, 0.0, 0.0),
        0x21 => decode_octahedral(n),
        0x27 => Vector3::new(unorm(n, 0, 10), unorm(n, 10, 10), unorm(n, 20, 10)),
        _ => unreachable!(),
    }
}
fn decode_octahedral(n: u32) -> Vector3 {
    let (x, y) = if n & 0x8000_0000 != 0 {
        (unorm(n, 0, 10), unorm(n, 10, 10))
    } else {
        (unorm(n, 0, 8), unorm(n, 8, 8))
    };
    let z = 1.0 - x.abs() - y.abs();

    let t = (-z).clamp(0.0, 1.0);
    let x = if x >= 0.0 { x - t } else { x + t };
    let y = if y >= 0.0 { y - t } else { y + t };

    Vector3::new(x, y, z)
}
fn unorm(v: u32, shift: u32, bits: u32) -> f32 {
    let max = (1u32 << bits) - 1;
    ((v >> shift) & max) as f32 * (2.0 / max as f32) - 1.0
}
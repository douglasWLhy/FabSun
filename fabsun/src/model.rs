//! GLTF 模型加载器
//! 使用 gltf crate 将 .gltf / .glb 文件
//! 转换为 wgpu GPU 资源 (缓冲区、纹理、绑定组)。

use std::path::Path;
use wgpu::util::DeviceExt;

use crate::mesh::{Mesh, Vertex};
use crate::texture::Texture;

// ============================================================
// Material — GPU 材质
// ============================================================

/// GPU 材质。
/// 持有包含纹理和采样器的 `BindGroup`。
#[allow(dead_code)]
pub struct Material {
    /// 调试用材质名称
    pub name: String,
    /// 绑定到片段着色器的组 (Group 1)
    pub bind_group: wgpu::BindGroup,
}

// ============================================================
// Model — 整个场景
// ============================================================

/// 整个场景的数据。
/// 持有多个 `Mesh` 和 `Material`。
pub struct Model {
    /// GPU 网格列表
    pub meshes: Vec<Mesh>,
    /// GPU 材质列表
    pub materials: Vec<Material>,
    /// 持有 GPU 纹理所有权的 Vector。
    /// wgpu 24+ 中虽然 BindGroup 具有内部引用计数，
    /// 但显式持有可以使生命周期更清晰。
    _textures: Vec<Texture>,
}

impl Model {
    // ============================================================
    // 公开接口
    // ============================================================

    /// 读取 GLTF / GLB 文件并创建 GPU 资源。
    ///
    /// # 参数
    /// - `device`  : wgpu 逻辑设备
    /// - `queue`   : wgpu 命令队列
    /// - `mat_bgl` : 材质用绑定组布局 (Group 1)
    /// - `path`    : GLTF / GLB 文件路径
    pub fn load_gltf(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mat_bgl: &wgpu::BindGroupLayout,
        path: impl AsRef<Path>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.as_ref();
        log::info!("开始加载 GLTF: {}", path.display());

        // 使用 gltf crate 解析文件。
        // buffers: 二进制块数据
        // images : 内嵌或外部引用的图像数据
        let (document, buffers, images) = gltf::import(path)?;

        // ---- 将纹理上传到 GPU ----
        let textures = Self::upload_textures(device, queue, &images);

        // ---- 用于无纹理材质的白色纹理 ----
        let white = Texture::create_white_1x1(device, queue);

        // ---- 创建材质 (BindGroup) ----
        let materials = Self::build_materials(device, mat_bgl, &document, &textures, &white);

        // ---- 创建网格 (顶点/索引缓冲区) ----
        let meshes = Self::build_meshes(device, &document, &buffers);

        log::info!(
            "GLTF 加载完成 → 网格数: {}, 材质数: {}",
            meshes.len(),
            materials.len(),
        );

        // 在纹理列表中添加白色纹理，由模型持有所有权
        let mut all_textures = textures;
        all_textures.push(white);

        Ok(Self {
            meshes,
            materials,
            _textures: all_textures,
        })
    }

    /// 返回空模型。
    /// 用于文件读取失败时的回退。
    pub fn empty() -> Self {
        Self {
            meshes: Vec::new(),
            materials: Vec::new(),
            _textures: Vec::new(),
        }
    }

    // ============================================================
    // 内部辅助函数 — 纹理
    // ============================================================

    /// 将 gltf::image::Data 转换为 RGBA8 并创建 GPU 纹理。
    fn upload_textures(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[gltf::image::Data],
    ) -> Vec<Texture> {
        images
            .iter()
            .enumerate()
            .map(|(i, img)| {
                // 将任意格式转换为 RGBA8
                let rgba = convert_to_rgba8(&img.pixels, img.format, img.width, img.height);
                Texture::from_rgba8(
                    device,
                    queue,
                    img.width,
                    img.height,
                    &rgba,
                    Some(&format!("纹理[{i}]")),
                    true, // 基础颜色纹理使用 sRGB
                )
            })
            .collect()
    }

    // ============================================================
    // 内部辅助函数 — 材质
    // ============================================================

    /// 从 GLTF 材质创建 GPU BindGroup。
    fn build_materials(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        document: &gltf::Document,
        textures: &[Texture],
        white: &Texture,
    ) -> Vec<Material> {
        document
            .materials()
            .map(|mat| {
                let pbr = mat.pbr_metallic_roughness();

                // 获取基础颜色纹理。
                // 如果材质未指定纹理，则使用白色纹理代替。
                let tex = pbr
                    .base_color_texture()
                    .and_then(|info| textures.get(info.texture().source().index()))
                    .unwrap_or(white);

                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(mat.name().unwrap_or("材质")),
                    layout,
                    entries: &[
                        // Binding 0 : 基础颜色纹理视图
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&tex.view),
                        },
                        // Binding 1 : 纹理采样器
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&tex.sampler),
                        },
                    ],
                });

                Material {
                    name: mat.name().unwrap_or("材质").to_string(),
                    bind_group,
                }
            })
            .collect()
    }

    // ============================================================
    // 内部辅助函数 — 网格
    // ============================================================

    /// 从 GLTF 网格 Primitive 创建 GPU 缓冲区。
    ///
    /// GLTF 的一个 Primitive = 对应本引擎的一个 Mesh。
    fn build_meshes(
        device: &wgpu::Device,
        document: &gltf::Document,
        buffers: &[gltf::buffer::Data],
    ) -> Vec<Mesh> {
        let mut meshes = Vec::new();

        for gltf_mesh in document.meshes() {
            for (prim_idx, primitive) in gltf_mesh.primitives().enumerate() {
                // 跳过非三角形列表 (线、点等)
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    log::debug!(
                        "{:?}[{}] 不是 Triangles，跳过",
                        gltf_mesh.name(),
                        prim_idx,
                    );
                    continue;
                }

                // 通过缓冲区访问器读取顶点数据
                let reader = primitive.reader(|buf| Some(&buffers[buf.index()]));

                // 顶点位置 (必须) — 如果不存在则跳过整个 Primitive
                let positions: Vec<[f32; 3]> = match reader.read_positions() {
                    Some(iter) => iter.collect(),
                    None => {
                        log::warn!(
                            "{:?}[{}] 没有位置数据，跳过",
                            gltf_mesh.name(),
                            prim_idx
                        );
                        continue;
                    }
                };

                let n = positions.len();

                // 法线 (如果没有，则用上方向 Y+ 填充)
                let normals: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|it| it.collect())
                    .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; n]);

                // UV 纹理坐标集合 0 (如果没有，则用原点填充)
                let tex_coords: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|tc| tc.into_f32().collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0]; n]);

                // 构建顶点数组 (将位置、法线、UV 整合到一个结构体中)
                let vertices: Vec<Vertex> = (0..n)
                    .map(|i| Vertex {
                        position: positions[i],
                        normal: *normals.get(i).unwrap_or(&[0.0, 1.0, 0.0]),
                        tex_coords: *tex_coords.get(i).unwrap_or(&[0.0, 0.0]),
                    })
                    .collect();

                // 索引列表 (如果没有，则用 0, 1, 2, ... 填充)
                let indices: Vec<u32> = reader
                    .read_indices()
                    .map(|it| it.into_u32().collect())
                    .unwrap_or_else(|| (0..n as u32).collect());

                if indices.is_empty() {
                    continue;
                }

                // 调试用名称
                let mesh_name =
                    format!("{}[{}]", gltf_mesh.name().unwrap_or("网格"), prim_idx,);

                // 创建 GPU 顶点缓冲区 (用于 VERTEX)
                let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("{mesh_name} 顶点")),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });

                // 创建 GPU 索引缓冲区 (用于 INDEX, u32)
                let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("{mesh_name} 索引")),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                });

                meshes.push(Mesh {
                    name: mesh_name,
                    vertex_buffer,
                    index_buffer,
                    index_count: indices.len() as u32,
                    // primitive.material().index() 为 None 表示默认材质
                    material_index: primitive.material().index(),
                });
            }
        }

        meshes
    }
}

// ============================================================
// 像素格式转换辅助函数 (模块私有)
// ============================================================

/// 将任意 gltf 图像格式转换为 RGBA8 字节流。
///
/// 由于 wgpu 处理大多数纹理为 Rgba8Unorm / Rgba8UnormSrgb，
/// 将 gltf 的各格式统一为 RGBA8。
fn convert_to_rgba8(
    pixels: &[u8],
    format: gltf::image::Format,
    _width: u32,
    _height: u32,
) -> Vec<u8> {
    match format {
        // ---- 8bit 格式 ----

        // 已经是 RGBA8 — 仅复制
        gltf::image::Format::R8G8B8A8 => pixels.to_vec(),

        // RGB8 → RGBA8 (用不透明度 255 填充 Alpha)
        gltf::image::Format::R8G8B8 => pixels
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255u8])
            .collect(),

        // R8 → 灰度 RGBA (R=G=B, A=255)
        gltf::image::Format::R8 => pixels.iter().flat_map(|&v| [v, v, v, 255u8]).collect(),

        // RG8 → RGBA (B=0, A=255)
        gltf::image::Format::R8G8 => pixels
            .chunks_exact(2)
            .flat_map(|c| [c[0], c[1], 0u8, 255u8])
            .collect(),

        // ---- 16bit 格式 (仅使用高位字节) ----
        // GLTF 是 LITTLE ENDIAN，因此各通道按 [low, high] 顺序排列

        // RGBA16 → RGBA8 (仅高位字节)
        gltf::image::Format::R16G16B16A16 => pixels
            .chunks_exact(8)
            .flat_map(|c| [c[1], c[3], c[5], c[7]])
            .collect(),

        // RGB16 → RGBA8 (高位字节 + A=255)
        gltf::image::Format::R16G16B16 => pixels
            .chunks_exact(6)
            .flat_map(|c| [c[1], c[3], c[5], 255u8])
            .collect(),

        // R16 → 灰度 RGBA
        gltf::image::Format::R16 => pixels
            .chunks_exact(2)
            .flat_map(|c| {
                let v = c[1];
                [v, v, v, 255u8]
            })
            .collect(),

        // RG16 → RGBA (B=0, A=255)
        gltf::image::Format::R16G16 => pixels
            .chunks_exact(4)
            .flat_map(|c| [c[1], c[3], 0u8, 255u8])
            .collect(),

        // ---- 32bit float 格式 ----

        // RGBA32F → RGBA8 ([0,1] 夹紧并乘以 255)
        gltf::image::Format::R32G32B32A32FLOAT => pixels
            .chunks_exact(16)
            .flat_map(|c| {
                let r = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                let g = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
                let b = f32::from_le_bytes([c[8], c[9], c[10], c[11]]);
                let a = f32::from_le_bytes([c[12], c[13], c[14], c[15]]);
                [
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    (a.clamp(0.0, 1.0) * 255.0) as u8,
                ]
            })
            .collect(),

        // RGB32F → RGBA8 (A=255)
        gltf::image::Format::R32G32B32FLOAT => pixels
            .chunks_exact(12)
            .flat_map(|c| {
                let r = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                let g = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
                let b = f32::from_le_bytes([c[8], c[9], c[10], c[11]]);
                [
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    255u8,
                ]
            })
            .collect(),
    }
}


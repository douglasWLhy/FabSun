//! 网格数据结构
//! 定义 GPU 顶点缓冲区、索引缓冲区和顶点布局。

use bytemuck::{Pod, Zeroable};

// ============================================================
// Vertex — GPU 顶点格式
// ============================================================

/// GPU 顶点数据。
/// 实现 #[repr(C)] 和 bytemuck::Pod / Zeroable，
/// 可以作为字节流直接拷贝到 wgpu::Buffer。
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    /// 顶点位置 (x, y, z)
    pub position: [f32; 3],
    /// 法线向量 (x, y, z)
    pub normal: [f32; 3],
    /// UV 纹理坐标 (u, v)
    pub tex_coords: [f32; 2],
}

impl Vertex {
    /// 返回 wgpu 的 VertexBufferLayout。
    /// 与着色器的 @location 对应。
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        use std::mem::size_of;
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // @location(0) : position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // @location(1) : normal
                wgpu::VertexAttribute {
                    offset: size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // @location(2) : tex_coords
                wgpu::VertexAttribute {
                    offset: size_of::<[f32; 6]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
}

// ============================================================
// Mesh — 带有 GPU 缓冲区的网格
// ============================================================

/// GPU 上的网格数据。
/// 对应 GLTF 的一个 Primitive。
#[allow(dead_code)]
pub struct Mesh {
    /// 调试用名称
    pub name: String,
    /// GPU 顶点缓冲区
    pub vertex_buffer: wgpu::Buffer,
    /// GPU 索引缓冲区 (u32)
    pub index_buffer: wgpu::Buffer,
    /// 用于绘制的索引数量
    pub index_count: u32,
    /// 使用的材质索引 (None = 默认材质)
    pub material_index: Option<usize>,
}

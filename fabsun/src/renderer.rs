//! 渲染器
//! 管理 wgpu 渲染管线、绑定组、深度纹理，
//! 并负责每一帧的绘制。

use wgpu::util::DeviceExt;

use crate::camera::{Camera, CameraUniform};
use crate::context::GpuContext;
use crate::mesh::Vertex;
use crate::model::Model;
use crate::texture::Texture;

// ============================================================
// Renderer
// ============================================================

/// 渲染器本体。
/// 持有管线、绑定组、深度纹理和摄像机 Uniform。
#[allow(dead_code)]
pub struct Renderer {
    // ---- 渲染管线 ----
    pipeline: wgpu::RenderPipeline,

    // ---- 绑定组布局 (公开：模型加载时从外部引用) ----
    /// Group 0 : 摄像机 Uniform 用布局
    pub camera_bgl: wgpu::BindGroupLayout,
    /// Group 1 : 材质 (纹理 + 采样器) 用布局
    pub material_bgl: wgpu::BindGroupLayout,

    // ---- 摄像机 Uniform ----
    camera_buffer: wgpu::Buffer,
    camera_bg: wgpu::BindGroup,
    camera_uniform: CameraUniform,

    // ---- 深度纹理 ----
    depth_tex: Texture,
}

impl Renderer {
    /// 初始化渲染器。
    /// 创建绑定组布局、管线和深度纹理。
    pub fn new(ctx: &GpuContext) -> Self {
        let device = &ctx.device;

        // ==================================================
        // 绑定组布局
        // ==================================================

        // Group 0 : 摄像机 Uniform (仅顶点着色器引用)
        let camera_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("摄像机 BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        // Group 1 : 材质 (仅片段着色器引用)
        //   Binding 0 : texture_2d<f32>  — 基础颜色纹理
        //   Binding 1 : sampler          — 纹理采样器
        let material_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("材质 BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // ==================================================
        // 摄像机 Uniform 缓冲区 & 绑定组
        // ==================================================

        let camera_uniform = CameraUniform::new();

        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("摄像机 Uniform 缓冲区"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("摄像机 BG"),
            layout: &camera_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // ==================================================
        // 深度纹理
        // ==================================================

        let depth_tex = Texture::create_depth_texture(device, ctx.config.width, ctx.config.height);

        // ==================================================
        // 着色器模块
        // ==================================================

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("主着色器"),
            // 编译时嵌入 src/shader.wgsl
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        // ==================================================
        // 管线布局
        // wgpu 28+:
        //   - bind_group_layouts 的类型更改为 &[Option<&BindGroupLayout>]
        //   - push_constant_ranges 更改为 immediate_size: u32
        // ==================================================

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("渲染管线布局"),
            bind_group_layouts: &[
                Some(&camera_bgl),   // Group 0
                Some(&material_bgl), // Group 1
            ],
            immediate_size: 0, // 不使用 Push Constant (Immediate)
        });

        // ==================================================
        // 渲染管线
        // ==================================================

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("主管线"),
            layout: Some(&pipeline_layout),

            // ---- 顶点着色器 ----
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout()],
                compilation_options: Default::default(),
            },

            // ---- 片段着色器 ----
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: ctx.config.format,
                    // 无 Alpha 混合 (不透明绘制)
                    // NOTE: Sponza 的叶子在着色器端使用 discard
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),

            // ---- Primitive 设置 ----
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                // Sponza 是 CCW (逆时针) 正面
                front_face: wgpu::FrontFace::Ccw,
                // 启用背面剔除以提高性能
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },

            // ---- 深度模板设置 ----
            // wgpu 29: depth_write_enabled 和 depth_compare 已更改为 Option 类型
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),

            // ---- 多重采样 (无 MSAA) ----
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },

            multiview_mask: None,
            // 管线缓存 (此次不使用)
            cache: None,
        });

        Self {
            pipeline,
            camera_bgl,
            material_bgl,
            camera_buffer,
            camera_bg,
            camera_uniform,
            depth_tex,
        }
    }

    // ============================================================
    // 更新方法
    // ============================================================

    /// 窗口调整大小时重新创建深度纹理。
    /// 应与 Surface 调整大小同时调用。
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.depth_tex = Texture::create_depth_texture(device, width, height);
    }

    /// 将摄像机的最新状态传输到 GPU Uniform 缓冲区。
    /// 应在每帧 render() 之前调用。
    pub fn update_camera(&mut self, queue: &wgpu::Queue, camera: &Camera) {
        self.camera_uniform.update(camera);
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&[self.camera_uniform]),
        );
    }

    // ============================================================
    // 渲染
    // ============================================================

    /// 渲染一帧。
    ///
    /// # 返回值
    /// - `true`  : 正常结束 (继续下一帧)
    /// - `false` : 致命错误 (建议结束应用)
    pub fn render(&self, ctx: &GpuContext, model: &Model) -> bool {
        // ---- 获取 Surface 纹理 ----
        // wgpu 29: get_current_texture() 返回 CurrentSurfaceTexture 枚举而非 Result
        let surface_tex = match ctx.surface.get_current_texture() {
            // 正常获取
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,

            // 次优 (如分辨率不匹配等): 此帧仍可绘制
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,

            // Surface 已过时 / 丢失: 将在下一帧重新配置
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                return true;
            }

            // 超时 / 窗口被遮挡: 跳过此帧
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return true;
            }

            // 验证错误: 致命
            wgpu::CurrentSurfaceTexture::Validation => {
                log::error!("get_current_texture 发生 wgpu 验证错误");
                return false;
            }
        };

        // ---- 创建颜色附件视图 ----
        let color_view = surface_tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // ---- 创建命令编码器 ----
        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("主编码器"),
            });

        // ---- 开始渲染通路 ----
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("主渲染通路"),

                // 颜色附件: 使用天空颜色清除
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    // wgpu 26+: 添加了 depth_slice 字段 (用于 3D 纹理切片)
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.08,
                            g: 0.12,
                            b: 0.18,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],

                // 深度模板附件: 使用最大深度 1.0 清除
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_tex.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),

                timestamp_writes: None,
                occlusion_query_set: None,
                // wgpu 28+: 添加了 multiview_mask 字段 (用于 VR 多视角)
                multiview_mask: None,
            });

            // ---- 设置管线和 Group 0 (摄像机) ----
            rpass.set_pipeline(&self.pipeline);
            rpass.set_bind_group(0, &self.camera_bg, &[]);

            // ---- 绘制调用 ----
            // TODO: 架构改进时应按 pipeline_id → material_id 排序
            //       以最小化 set_pipeline / set_bind_group 的调用次数。
            for mesh in &model.meshes {
                // 选择网格的材质。
                // 如果 material_index 为 None 或超出范围，则回退到第一个材质。
                let material = mesh
                    .material_index
                    .and_then(|idx| model.materials.get(idx))
                    .or_else(|| model.materials.first());

                // 如果完全不存在材质，则跳过
                let Some(mat) = material else { continue };

                // 设置 Group 1 (材质)
                rpass.set_bind_group(1, &mat.bind_group, &[]);

                // 设置顶点缓冲区、索引缓冲区并绘制
                rpass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                rpass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                rpass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        } // 渲染通路结束 → 命令被写入 encoder

        // ---- 将命令提交到队列并显示在屏幕上 ----
        ctx.queue.submit(std::iter::once(encoder.finish()));
        surface_tex.present();

        true
    }
}


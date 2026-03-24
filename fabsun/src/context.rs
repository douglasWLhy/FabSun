//! GPU 上下文
//! 初始化并管理 wgpu 的 Instance, Adapter, Device, Queue, Surface。

use std::sync::Arc;
use winit::window::Window;

/// 包含 wgpu 所有 GPU 资源的结构体。
pub struct GpuContext {
    /// 交换链表面 (窗口的绘制目标)
    pub surface: wgpu::Surface<'static>,
    /// 逻辑设备 (向 GPU 发送命令的入口)
    pub device: wgpu::Device,
    /// 命令队列
    pub queue: wgpu::Queue,
    /// Surface 设置 (格式、尺寸、呈现模式等)
    pub config: wgpu::SurfaceConfiguration,
    /// 当前窗口尺寸
    pub size: winit::dpi::PhysicalSize<u32>,
    /// 窗口句柄 (通过 Arc 共享)
    pub window: Arc<Window>,
}

impl GpuContext {
    /// 异步初始化 GPU 上下文。
    pub async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();

        // wgpu 29: 由于 InstanceDescriptor 不再实现 Default
        //          使用 new_without_display_handle()。
        //          在 Metal / Vulkan / DX12 中不需要 display handle。
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());

        // 传递 Arc<Window> 后，Surface 的生命周期变为 'static。
        let surface = instance
            .create_surface(window.clone())
            .expect("创建 Surface 失败");

        // 请求高性能 GPU 适配器。
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("获取 GPU 适配器失败");

        log::info!("使用的适配器: {:?}", adapter.get_info());

        // 创建逻辑设备和命令队列。
        // wgpu 28+: request_device 的第2个参数已废止 (trace 已集成到 DeviceDescriptor)。
        // wgpu 27+: 添加了 memory_hints / experimental_features / trace 字段。
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("主设备"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
                ..Default::default()
            })
            .await
            .expect("创建 GPU 设备失败");

        // 获取 Surface 的能力并优先选择 sRGB 格式。
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        Self {
            window,
            surface,
            device,
            queue,
            config,
            size,
        }
    }

    /// 返回对窗口的引用。
    #[inline]
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// 窗口调整大小时重新配置 Surface。
    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }
}


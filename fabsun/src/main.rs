//! 入口点
//! 实现 winit 0.30 的 ApplicationHandler，
//! 管理窗口创建、事件处理和渲染循环。

// ============================================================
// 模块声明
// ============================================================
mod camera;
mod context;
mod mesh;
mod model;
mod renderer;
mod texture;

use std::sync::Arc;

use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};

use camera::{Camera, CameraController};
use context::GpuContext;
use model::Model;
use renderer::Renderer;

// ============================================================
// AppState — 应用程序的所有状态
// ============================================================

/// 包含了GPU上下文、渲染器、模型和相机的结构体。
/// 在winit的`resumed`回调中初始化
struct AppState {
    ctx: GpuContext,
    renderer: Renderer,
    model: Model,
    camera: Camera,
    cam_ctrl: CameraController,
}

impl AppState {
    /// 初始化gpu渲染器、相机、场景
    ///
    /// `pollster::block_on 异步等待wgpu加载完成
    fn new(window: Arc<Window>) -> Self {
        // 异步初始化gpu上下文
        let ctx = pollster::block_on(GpuContext::new(window));

        // 初始化渲染器（管道绑定组、深度纹理）
        let renderer = Renderer::new(&ctx);

        // ---- 加载GLTF模型 ----
        // 从assets/sponza/sponza.gltf加载模型。
        // 如果文件不存在，则回退到空模型。
        let model_path = "/Users/apple/Desktop/code/rust/FabSun/fabsun/asserts/sponza/sponza.gltf";
        let model =
            match Model::load_gltf(&ctx.device, &ctx.queue, &renderer.material_bgl, model_path) {
                Ok(m) => {
                    log::info!("模型加载成功：{}", model_path);
                    m
                }
                Err(e) => {
                    log::error!(
                        "模型加载失败: {e}
                        → 请将 assets/sponza/sponza.gltf 文件放置好。
                        → 将在空场景中启动。"
                    );
                    Model::empty()
                }
            };

        // ---- 相机的初始设置 ----
        // 适合Intel Sponza（米制单位）的初始位置和视野角度
        let aspect = ctx.config.width as f32 / ctx.config.height as f32;
        let camera = Camera {
            eye: glam::Vec3::new(0.0, 1.8, 5.0),
            target: glam::Vec3::new(0.0, 1.8, 0.0),
            up: glam::Vec3::Y,
            aspect,
            fovy: std::f32::consts::FRAC_PI_3, // 60°
            znear: 0.01,
            zfar: 500.0,
        };

        // 相机控制器（移动速度: 0.5 m/frame）
        let cam_ctrl = CameraController::new(0.5);

        Self {
            ctx,
            renderer,
            model,
            camera,
            cam_ctrl,
        }
    }

    /// 更新框架并渲染。
    ///
    /// # 返回值
    /// `true` = 继续执行, `false` = 致命错误（终止）
    fn tick(&mut self) -> bool {
        // 根据键盘输入移动摄像头
        self.cam_ctrl.update(&mut self.camera);

        // 将摄像机 Uniform 传输到 GPU 缓冲区
        self.renderer.update_camera(&self.ctx.queue, &self.camera);

        // 执行渲染
        self.renderer.render(&self.ctx, &self.model)
    }
}

// ============================================================
// App — winit ApplicationHandler 实现
// ============================================================

/// winit 应用程序本体。
/// state 在 resumed 回调中初始化，因此使用 Option 包裹。
struct App {
    state: Option<AppState>,
}

impl ApplicationHandler for App {
    /// 应用启动 / 恢复时调用 (在 macOS 上一定会调用)。
    /// 在此处进行窗口创建和所有 GPU 资源的初始化。
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // winit 0.30: 通过 ActiveEventLoop 创建窗口。
        // WindowBuilder 已废弃。
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("FabSun Engine — Sponza")
                        .with_inner_size(winit::dpi::LogicalSize::new(1280.0f64, 720.0)),
                )
                .expect("创建窗口失败"),
        );

        log::info!("已创建窗口: {}×{}", 1280, 720);

        self.state = Some(AppState::new(window));
    }

    /// 处理窗口事件。
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // 如果 state 尚未初始化，则忽略事件
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            // ---- 关闭窗口 ----
            WindowEvent::CloseRequested => {
                log::info!("收到 CloseRequested → 结束");
                event_loop.exit();
            }

            // ---- 键盘输入 ----
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                if let PhysicalKey::Code(key_code) = key_event.physical_key {
                    // ESC 键退出
                    if key_code == winit::keyboard::KeyCode::Escape
                        && key_event.state == ElementState::Pressed
                    {
                        log::info!("ESC 键 → 结束");
                        event_loop.exit();
                        return;
                    }

                    // 其他按键传递给摄像机控制器
                    state
                        .cam_ctrl
                        .process_key(key_code, key_event.state == ElementState::Pressed);
                }
            }

            // ---- 窗口缩放 ----
            WindowEvent::Resized(new_size) => {
                log::debug!("缩放: {}×{}", new_size.width, new_size.height);

                // 重新配置 Surface
                state.ctx.resize(new_size);

                // 重新创建深度纹理
                state
                    .renderer
                    .resize(&state.ctx.device, new_size.width, new_size.height);

                // 更新摄像机宽高比
                if new_size.height > 0 {
                    state.camera.aspect = new_size.width as f32 / new_size.height as f32;
                }
            }

            // ---- 重绘请求 ----
            WindowEvent::RedrawRequested => {
                if !state.tick() {
                    log::error!("致命渲染错误 → 结束");
                    event_loop.exit();
                }
            }

            _ => {}
        }
    }

    /// 在事件循环进入下一次等待之前调用。
    /// 通过每帧请求重绘来实现游戏循环。
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.ctx.window().request_redraw();
        }
    }
}

// ============================================================
// main — 入口点
// ============================================================

fn main() {
    // 初始化日志。
    // 可以通过环境变量 RUST_LOG=info / RUST_LOG=debug 更改详细程度。
    env_logger::init();

    log::info!("FabSun Engine 启动");

    // 创建 EventLoop 事件循环
    let event_loop = EventLoop::new().expect("EventLoop 启动失败");

    // 实现渲染功能的 App
    let mut app = App { state: None };

    // winit 0.30: EventLoop::run() 已废弃，使用 run_app()
    event_loop
        .run_app(&mut app)
        .expect("执行事件循环失败");

    log::info!("FabSun Engine 结束");
}

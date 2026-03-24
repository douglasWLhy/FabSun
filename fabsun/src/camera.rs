//! 摄像机
//! 提供视图矩阵、投影矩阵的计算以及
//! 通过键盘进行摄像机操作的功能。

use glam::{Mat4, Vec3};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

// ============================================================
// Camera — 视图 / 投影参数
// ============================================================

/// 3D 摄像机参数。
pub struct Camera {
    /// 摄像机位置 (世界空间)
    pub eye: Vec3,
    /// 注视点 (世界空间)
    pub target: Vec3,
    /// 上方向向量
    pub up: Vec3,
    /// 宽高比 (width / height)
    pub aspect: f32,
    /// 纵向视野角 (弧度)
    pub fovy: f32,
    /// 近裁剪面
    pub znear: f32,
    /// 远裁剪面
    pub zfar: f32,
}

impl Camera {
    /// 计算 视图 × 投影 矩阵。
    /// wgpu 使用右手坐标系 + 深度范围 [0, 1]。
    pub fn build_view_proj(&self) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye, self.target, self.up);
        let proj = Mat4::perspective_rh(self.fovy, self.aspect, self.znear, self.zfar);
        proj * view
    }
}

// ============================================================
// CameraUniform — GPU 传输用数据
// ============================================================

/// 传输到 GPU 的摄像机 Uniform 数据。
/// 使用 #[repr(C)] 保证 C 布局，并通过 bytemuck 转换为字节流。
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    /// 视图 × 投影 矩阵 (列优先)
    pub view_proj: [[f32; 4]; 4],
    /// 模型矩阵 (列优先)
    pub model: [[f32; 4]; 4],
    /// 摄像机位置 (w 为未使用的填充)
    pub eye_pos: [f32; 4],
}

impl CameraUniform {
    /// 使用单位矩阵初始化。
    pub fn new() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            model: Mat4::IDENTITY.to_cols_array_2d(),
            eye_pos: [0.0; 4],
        }
    }

    /// 将摄像机的最新状态反映到 Uniform 中。
    pub fn update(&mut self, camera: &Camera) {
        self.view_proj = camera.build_view_proj().to_cols_array_2d();
        self.model = Mat4::IDENTITY.to_cols_array_2d();
        self.eye_pos = [camera.eye.x, camera.eye.y, camera.eye.z, 1.0];
    }
}

impl Default for CameraUniform {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// CameraController — WASD + QE 键盘操作
// ============================================================

/// 通过键盘操作摄像机的控制器。
pub struct CameraController {
    /// 每帧的移动量 (m/frame)
    speed: f32,
    /// 当前按下的按键集合
    pressed: HashSet<KeyCode>,
}

impl CameraController {
    pub fn new(speed: f32) -> Self {
        Self {
            speed,
            pressed: HashSet::new(),
        }
    }

    /// 接收按键按下/释放事件。
    pub fn process_key(&mut self, key: KeyCode, is_pressed: bool) {
        if is_pressed {
            self.pressed.insert(key);
        } else {
            self.pressed.remove(&key);
        }
    }

    /// 根据按下的按键更新摄像机。
    /// 在 `about_to_wait` 等帧同步时机调用。
    pub fn update(&self, camera: &mut Camera) {
        let forward = (camera.target - camera.eye).normalize_or_zero();
        let right = forward.cross(camera.up).normalize_or_zero();
        let up = camera.up;
        let s = self.speed;

        // 前后移动 (W / S / ↑ / ↓)
        if self.pressed.contains(&KeyCode::KeyW) || self.pressed.contains(&KeyCode::ArrowUp) {
            camera.eye += forward * s;
            camera.target += forward * s;
        }
        if self.pressed.contains(&KeyCode::KeyS) || self.pressed.contains(&KeyCode::ArrowDown) {
            camera.eye -= forward * s;
            camera.target -= forward * s;
        }
        // 左右移动 (A / D / ← / →)
        if self.pressed.contains(&KeyCode::KeyA) || self.pressed.contains(&KeyCode::ArrowLeft) {
            camera.eye -= right * s;
            camera.target -= right * s;
        }
        if self.pressed.contains(&KeyCode::KeyD) || self.pressed.contains(&KeyCode::ArrowRight) {
            camera.eye += right * s;
            camera.target += right * s;
        }
        // 上下移动 (Q / E)
        if self.pressed.contains(&KeyCode::KeyQ) {
            camera.eye += up * s;
            camera.target += up * s;
        }
        if self.pressed.contains(&KeyCode::KeyE) {
            camera.eye -= up * s;
            camera.target -= up * s;
        }
    }
}

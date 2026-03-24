// ============================================================
// FabSun 引擎 — 主着色器 (WGSL)
// 组 0 : 相机统一变量 (顶点着色器)
// 组 1 : 材质 (片段着色器)
// ============================================================

// ---------- 统一uniform缓冲区 (Group 0, Binding 0) ----------

struct CameraUniform {
    view_proj : mat4x4<f32>,   // 视图 × 投影矩阵
    model     : mat4x4<f32>,   // 模型矩阵
    eye_pos   : vec4<f32>,     // 相机位置（x,y,z,w w齐次坐标notuse）
}

@group(0) @binding(0)
var<uniform> camera : CameraUniform;

// ---------- 材质 (Group 1) ----------

@group(1) @binding(0)
var t_base_color : texture_2d<f32>;   // 基础颜色纹理

@group(1) @binding(1)
var s_base_color : sampler;           // 纹理采样器

// ---------- 顶点着色器 输入输出 ----------

struct VertexInput {
    @location(0) position   : vec3<f32>,
    @location(1) normal     : vec3<f32>,
    @location(2) tex_coords : vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) world_normal  : vec3<f32>,
    @location(1) tex_coords    : vec2<f32>,
}

// ---------- 顶点着色器 ----------

@vertex
fn vs_main(in : VertexInput) -> VertexOutput {
    var out : VertexOutput;

    // 将世界空间转换为裁剪空间进行投影
    let world_pos     = camera.model * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_pos;

    // 将法线转换为世界空间（假设均匀缩放）
    out.world_normal = normalize((camera.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.tex_coords   = in.tex_coords;
    return out;
}

// ---------- 片段着色器 ----------

@fragment
fn fs_main(in : VertexOutput) -> @location(0) vec4<f32> {
    // 采样基础颜色
    let base_color = textureSample(t_base_color, s_base_color, in.tex_coords);

    // 如果alpha值非常低 则丢弃 停止渲染
    if base_color.a < 0.05 {
        discard;
    }

    // 环境光+扩散光模型
    let light_dir = normalize(vec3<f32>(1.0, 3.0, 1.5));
    let n_dot_l   = max(dot(in.world_normal, light_dir), 0.0);
    let ambient   = 0.25;
    let diffuse   = n_dot_l * 0.75;
    let lighting  = ambient + diffuse;

    return vec4<f32>(base_color.rgb * lighting, 1.0);
}

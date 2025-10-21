use std::{env, fs, path::PathBuf};

fn main() {
    // 项目根目录
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let shader_dir = manifest_dir.join("src\\shaders");

    println!("cargo:warning=Shader dir: {:?}", shader_dir);

    // 输出目录
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::create_dir_all(&out_dir).unwrap();

    // 编译每个着色器
    for shader in ["triangle.vert", "triangle.frag"] {
        let src_path = shader_dir.join(shader);
        println!("cargo:warning=Compiling shader: {:?}", src_path);

        // ✅ 使用 shaderc 编译 GLSL → SPIR-V
        let mut compiler = shaderc::Compiler::new().unwrap();
        let shader_kind = if shader.ends_with(".vert") {
            shaderc::ShaderKind::Vertex
        } else {
            shaderc::ShaderKind::Fragment
        };

        let src = fs::read_to_string(&src_path)
            .unwrap_or_else(|_| panic!("❌ Cannot find shader source file: {:?}", src_path));

        let binary_result = compiler
            .compile_into_spirv(&src, shader_kind, shader, "main", None)
            .expect("Shader compilation failed");

        let spirv_path = out_dir.join(format!("{shader}.spv"));
        fs::write(&spirv_path, binary_result.as_binary_u8()).unwrap();

        println!("cargo:warning=Compiled -> {:?}", spirv_path);
        println!("cargo:rerun-if-changed={}", src_path.display());
    }
}

#[allow(unused)]
use ash::{vk, Entry, Instance};
#[allow(unused)]
use winit::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use anyhow::{Ok, Result};
#[allow(unused)]
use std::{ffi::CString, os::raw::c_char};
fn main() -> Result<()> { 

    let application_name = CString::new("Triangle").unwrap();
    let engine_name = CString::new("no engine").unwrap();
    let entry = unsafe{Entry::load()?};
    let application_info = vk::ApplicationInfo::builder()
        .application_name(&application_name)
        .application_version(vk::make_api_version(0, 1, 0, 0))
        .engine_name(&engine_name)
        .engine_version(vk::make_api_version(0, 1, 0, 0))
        .api_version(vk::make_api_version(0, 1, 0, 0));
    let instance_create_info = vk::InstanceCreateInfo::builder()
        .application_info(&application_info);
    let instance = unsafe{ entry.create_instance(&instance_create_info, None)?};
    Ok(())
}
// fn main() -> Result<()> {
//     // 1️⃣ 创建窗口
//     let event_loop = EventLoop::new().unwrap();
//     let window = WindowBuilder::new()
//         .with_title("Ash + Winit Triangle")
//         .build(&event_loop)
//         .unwrap();

//     // 2️⃣ 初始化 Vulkan Entry & Instance
//     let entry = unsafe { Entry::load().unwrap() };

//     let app_name = CString::new("Triangle").unwrap();
//     let layer_names = [CString::new("VK_LAYER_KHRONOS_validation").unwrap()];
//     let layer_ptrs: Vec<*const c_char> = layer_names.iter().map(|l| l.as_ptr()).collect();

//     let app_info = vk::ApplicationInfo::builder()
//         .application_name(&app_name)
//         .application_version(0)
//         .engine_name(&app_name)
//         .engine_version(0)
//         .api_version(vk::make_api_version(0, 1, 3, 0));

//     let extensions = ash_window::enumerate_required_extensions(&window).unwrap();
//     let ext_ptrs: Vec<*const i8> = extensions.iter().map(|e| e.as_ptr()).collect();

//     let create_info = vk::InstanceCreateInfo::builder()
//         .application_info(&app_info)
//         .enabled_layer_names(&layer_ptrs)
//         .enabled_extension_names(&ext_ptrs);

//     let instance = unsafe { entry.create_instance(&create_info, None) }.unwrap();

//     // 3️⃣ 创建 Surface
//     let surface = unsafe {
//         ash_window::create_surface(&entry, &instance, &window, None).unwrap()
//     };
//     println!("✅ Vulkan surface created: {:?}", surface);

//     // 4️⃣ 主事件循环
//     event_loop.run(move |event, elwt| match event {
//         Event::WindowEvent { event, .. } => match event {
//             WindowEvent::CloseRequested => elwt.exit(),
//             _ => {}
//         },
//         Event::AboutToWait => {
//             // GPU 渲染逻辑可放这里
//         }
//         _ => {}
//     }).unwrap();

//     // 注意：销毁逻辑略。正式项目应在退出前 destroy_surface + destroy_instance
// }

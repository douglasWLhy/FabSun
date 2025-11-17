mod app;
use crate::app::App;
use anyhow::Result;
use winit::event_loop::EventLoop;
fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let mut app = App::default();

    let event_loop = EventLoop::new()?;
    event_loop.run_app(&mut app)?;
    Ok(())
}

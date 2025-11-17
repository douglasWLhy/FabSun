use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use winit::{
    event::WindowEvent,
    event_loop::{self, ActiveEventLoop},
    window::{Window, WindowAttributes, WindowId},
};
mod renderer;
use renderer::Renderer;
pub struct Engine {
    renderers: HashMap<WindowId, Renderer>,
    windows: HashMap<WindowId, Arc<Window>>,
    primary_window_id: WindowId,
}

impl Engine {
    pub fn new(event_loop: &ActiveEventLoop) -> Result<Self> {
        let primary_window = event_loop.create_window(WindowAttributes::default())?;
        let primary_window_id = primary_window.id();

        let windows = HashMap::from([(primary_window_id, Arc::new(primary_window))]);

        let renderers = windows
            .iter()
            .map(|(id, window)| {
                let renderers = Renderer::new(&window.clone()).unwrap();
                (*id, renderers)
            })
            .collect::<HashMap<_, _>>();
        Ok(Self {
            renderers,
            windows,
            primary_window_id: primary_window_id,
        })
    }

    pub fn window_event(&mut self, ev_loop: &ActiveEventLoop, win_id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => {
                if win_id == self.primary_window_id {
                    println!("window closed");
                    ev_loop.exit();
                } else {
                    println!("window either closed");
                    self.windows.remove(&win_id);
                    self.renderers.remove(&win_id);
                }
            }
            _ => {}
        }
    }
}

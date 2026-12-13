//! Headless screenshots with Slint's software renderer (no display needed).
//!
//! `BETA_SCREENSHOT_DIR=out beta-examination run.txt` renders every tab to
//! `out/tab-N.ppm` and exits. Used for documentation and CI smoke tests.

use std::path::Path;
use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, Rgb8Pixel};

struct ShotPlatform(Rc<MinimalSoftwareWindow>);

impl Platform for ShotPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// `width × height` logical pixels at `scale` (e.g. 2.0 for a HiDPI screen).
pub fn install(width: u32, height: u32, scale: f32) -> Rc<MinimalSoftwareWindow> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let _ = slint::platform::set_platform(Box::new(ShotPlatform(window.clone())));
    window
        .window()
        .dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    window.set_size(PhysicalSize::new(
        (width as f32 * scale) as u32,
        (height as f32 * scale) as u32,
    ));
    window
}

/// Move the mouse to a logical position (hover effects in screenshots).
pub fn pointer_at(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

pub fn capture(window: &MinimalSoftwareWindow, path: &Path) -> std::io::Result<()> {
    let size = window.size();
    let (w, h) = (size.width as usize, size.height as usize);
    let mut buf = vec![Rgb8Pixel::new(255, 255, 255); w * h];
    // Let layouts settle (list views instantiate rows lazily).
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|r| {
            r.render(&mut buf, w);
        });
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &buf {
        out.extend_from_slice(&[p.r, p.g, p.b]);
    }
    std::fs::write(path, out)
}

//! The `screenshot` command.
//!
//! Two optional features provide it, and an app can enable either or both:
//!
//! - `screenshot-render` asks GPUI's renderer for the frame. It works when
//!   the window is hidden or covered, but it turns on GPUI's `test-support`
//!   feature, and GPUI implements it on Windows and macOS only.
//! - `screenshot-capture` asks the operating system for the window's pixels
//!   through the `xcap` crate, on Windows and macOS. It needs no GPUI test
//!   code, but it needs an unlocked desktop session with the window on
//!   screen: a locked or disconnected session yields a black image or an error.
//!
//! With both enabled, the renderer is tried first.

use uipilot_core::{AgentError, Response};

use crate::g::AsyncApp;
use crate::platform::WindowState;

#[cfg(any(feature = "screenshot-render", feature = "screenshot-capture"))]
type Pixels = (u32, u32, Vec<u8>);

pub(crate) async fn capture(window: &WindowState, cx: &mut AsyncApp) -> Response {
    #[cfg(not(any(feature = "screenshot-render", feature = "screenshot-capture")))]
    {
        let _ = (window, cx);
        Err(AgentError::NotSupported(
            "built without a screenshot feature; enable `screenshot-render` or \
             `screenshot-capture` on uipilot_gpui"
                .into(),
        ))
    }

    #[cfg(any(feature = "screenshot-render", feature = "screenshot-capture"))]
    {
        let mut failures: Vec<String> = Vec::new();

        #[cfg(feature = "screenshot-render")]
        match render(window, cx) {
            Ok(pixels) => return encode(pixels),
            Err(reason) => failures.push(format!("renderer: {reason}")),
        }

        #[cfg(feature = "screenshot-capture")]
        match os_capture(window, cx) {
            Ok(pixels) => return encode(pixels),
            Err(reason) => failures.push(format!("window capture: {reason}")),
        }

        Err(AgentError::NotSupported(format!(
            "no screenshot: {}",
            failures.join("; ")
        )))
    }
}

/// The frame GPUI last drew, from its own renderer.
#[cfg(feature = "screenshot-render")]
fn render(window: &WindowState, cx: &mut AsyncApp) -> Result<Pixels, String> {
    let image = cx
        .update(|cx| {
            window
                .handle
                .update(cx, |_, window, _| window.render_to_image())
        })
        .map_err(|_| "the window is gone".to_owned())?
        .map_err(|error| error.to_string())?;
    Ok((image.width(), image.height(), image.into_raw()))
}

#[cfg(all(
    feature = "screenshot-capture",
    not(any(target_os = "windows", target_os = "macos"))
))]
fn os_capture(_window: &WindowState, _cx: &mut AsyncApp) -> Result<Pixels, String> {
    Err("`screenshot-capture` supports Windows and macOS only".into())
}

/// The window's pixels as the operating system composites them.
#[cfg(all(
    feature = "screenshot-capture",
    any(target_os = "windows", target_os = "macos")
))]
fn os_capture(window: &WindowState, cx: &mut AsyncApp) -> Result<Pixels, String> {
    let title = cx
        .update(|cx| {
            window
                .handle
                .update(cx, |_, window, _| window.window_title())
        })
        .map_err(|_| "the window is gone".to_owned())?;
    let pid = std::process::id();
    let ours: Vec<xcap::Window> = xcap::Window::all()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|candidate| candidate.pid().is_ok_and(|candidate| candidate == pid))
        .collect();
    // Prefer the window with the matching title; an app with one window needs no match.
    let found = ours
        .iter()
        .find(|candidate| candidate.title().is_ok_and(|candidate| candidate == title))
        .or_else(|| ours.first())
        .ok_or("the operating system lists no window for this process")?;
    let image = capture_window(found).map_err(|error| error.to_string())?;
    Ok((image.width(), image.height(), image.into_raw()))
}

#[cfg(all(feature = "screenshot-capture", target_os = "macos"))]
fn capture_window(window: &xcap::Window) -> xcap::XCapResult<image::RgbaImage> {
    window.capture_image()
}

/// On Windows, try the window-capture API first. If it fails, capture the
/// window's rectangle from its monitor; whatever covers the window is then
/// captured with it.
#[cfg(all(feature = "screenshot-capture", target_os = "windows"))]
fn capture_window(window: &xcap::Window) -> xcap::XCapResult<image::RgbaImage> {
    if window.is_minimized()? {
        return Err(xcap::XCapError::new("the window is minimized"));
    }
    if let Ok(image) = window.capture_image() {
        return Ok(image);
    }
    let monitor = window.current_monitor()?;
    let left = (window.x()? - monitor.x()?).max(0);
    let top = (window.y()? - monitor.y()?).max(0);
    let right = (window.x()? - monitor.x()? + window.width()? as i32).min(monitor.width()? as i32);
    let bottom =
        (window.y()? - monitor.y()? + window.height()? as i32).min(monitor.height()? as i32);
    if right <= left || bottom <= top {
        return Err(xcap::XCapError::new("the window is off its monitor"));
    }
    monitor.capture_region(
        left as u32,
        top as u32,
        (right - left) as u32,
        (bottom - top) as u32,
    )
}

#[cfg(any(feature = "screenshot-render", feature = "screenshot-capture"))]
fn encode((width, height, rgba): Pixels) -> Response {
    use base64::Engine as _;
    use image::ImageEncoder as _;

    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|error| AgentError::Internal(format!("PNG encoding failed: {error}")))?;
    Ok(uipilot_core::ResponseBody::Image {
        format: "png".into(),
        width,
        height,
        data: base64::engine::general_purpose::STANDARD.encode(png),
    })
}

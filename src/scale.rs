//! The size of the whole interface, on top of the scale of Windows. The window gets the message Windows sends when
//! it goes to a screen with another scale, so text, controls, menus and pictures are all drawn sharp at the new size.
use crate::settings::Settings;
use crate::workspace::Workspace;
use gpui::{Context, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, IsIconic, IsZoomed, SIZE_MAXIMIZED, SIZE_RESTORED, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos, WM_DPICHANGED, WM_SIZE,
};

/// Minimum, maximum and step size for the interface scale slider, in percent.
pub const MIN_SCALE: u32 = 50;
pub const MAX_SCALE: u32 = 150;
pub const SCALE_STEP: u32 = 5;

/// Clamps `value` to `MIN_SCALE..=MAX_SCALE` and snaps it to the nearest `SCALE_STEP`.
pub fn normalize_scale(value: u32) -> u32 {
    let clamped = value.clamp(MIN_SCALE, MAX_SCALE);
    let offset = clamped - MIN_SCALE;
    let rounded = ((offset + SCALE_STEP / 2) / SCALE_STEP) * SCALE_STEP;
    (MIN_SCALE + rounded).min(MAX_SCALE)
}

/// The dots per inch that draw at `scale` on a screen with `screen` of them.
fn dots(screen: u32, scale: u32) -> u32 {
    (screen * scale + 50) / 100
}

fn window_handle(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as _)),
        _ => None,
    }
}

/// How much larger than Windows asks the window draws now.
pub fn drawn(window: &Window) -> f32 {
    // SAFETY: the window exists while it is borrowed.
    let screen = window_handle(window).map(|handle| unsafe { GetDpiForWindow(handle) });
    screen.filter(|screen| *screen > 0).map_or(1., |screen| window.scale_factor() * 96. / screen as f32)
}

/// The window keeps its place and its size on the screen. Runs while nothing of GPUI is borrowed: the window
/// answers inside each call.
fn send(handle: HWND, dots: u32) {
    // SAFETY: the interface thread owns the window, and calls this; a handle already closed makes the calls fail.
    unsafe {
        let (mut place, mut inside) = (RECT::default(), RECT::default());
        if IsIconic(handle).as_bool() || GetWindowRect(handle, &mut place).is_err() {
            return;
        }
        let both = WPARAM((dots | dots << 16) as usize);
        SendMessageW(handle, WM_DPICHANGED, Some(both), Some(LPARAM(&raw const place as isize)));
        let full = IsZoomed(handle).as_bool();
        if full {
            // GPUI takes a maximized window to the edges of the screen, without the frame Windows keeps outside.
            let (width, height) = (place.right - place.left, place.bottom - place.top);
            let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            let _ = SetWindowPos(handle, None, place.left, place.top, width, height, how);
        }
        // The size in pixels is the same, so Windows itself says nothing.
        if GetClientRect(handle, &mut inside).is_ok() {
            let size = LPARAM((inside.right | inside.bottom << 16) as isize);
            let kind = if full { SIZE_MAXIMIZED } else { SIZE_RESTORED };
            SendMessageW(handle, WM_SIZE, Some(WPARAM(kind as usize)), Some(size));
        }
    }
}

impl Workspace {
    /// Draws at the chosen scale, also after the window went to another screen.
    pub fn fit_scale(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(handle) = window_handle(window) else {
            return;
        };
        // SAFETY: the window exists while it is borrowed.
        let wanted = dots(unsafe { GetDpiForWindow(handle) }, self.settings.scale);
        if wanted > 0 && (window.scale_factor() * 96.).round() as u32 != wanted {
            cx.spawn(async move |_, _| send(handle, wanted)).detach();
        }
    }
}

impl Settings {
    /// The nearest valid slider value to a hand-edited or legacy saved scale.
    pub fn sane_scale(&self) -> u32 {
        normalize_scale(self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_multiplies_the_one_of_windows() {
        assert_eq!([50, 100, 150].map(|scale| dots(96, scale)), [48, 96, 144]);
        assert_eq!(dots(144, 125), 180);
        let steps: Vec<u32> = (MIN_SCALE..=MAX_SCALE).step_by(SCALE_STEP as usize).collect();
        assert_eq!(steps.first(), Some(&50));
        assert_eq!(steps.last(), Some(&150));
        assert_eq!(steps.len(), 21);
        // Every 5% step yields a strictly larger DPI on every usual screen.
        for screen in [96, 120, 144, 168, 192] {
            let values: Vec<u32> = steps.iter().map(|&scale| dots(screen, scale)).collect();
            assert!(values.is_sorted_by(|a, b| a < b), "screen {screen}: {values:?}");
        }
    }

    #[test]
    fn a_scale_that_is_not_offered_becomes_one_that_is() {
        for (saved, used) in [
            (0, 50),
            (70, 70),
            (72, 70),
            (73, 75),
            (74, 75),
            (100, 100),
            (125, 125),
            (135, 135),
            (150, 150),
            (9000, 150),
        ] {
            assert_eq!(Settings { scale: saved, ..Settings::default() }.sane_scale(), used);
        }
    }
}

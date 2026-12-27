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

/// In percent.
pub const SCALES: [u32; 9] = [50, 70, 80, 90, 100, 110, 125, 135, 150];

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
    /// The offered scale nearest to a hand-edited one.
    pub fn sane_scale(&self) -> u32 {
        SCALES.into_iter().min_by_key(|scale| scale.abs_diff(self.scale)).unwrap_or(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_multiplies_the_one_of_windows() {
        assert_eq!([50, 100, 150].map(|scale| dots(96, scale)), [48, 96, 144]);
        assert_eq!(dots(144, 125), 180);
        // Every value is a different size on every usual screen.
        for screen in [96, 120, 144, 168, 192] {
            assert!(SCALES.map(|scale| dots(screen, scale)).is_sorted_by(|a, b| a < b));
        }
    }

    #[test]
    fn a_scale_that_is_not_offered_becomes_one_that_is() {
        for (saved, used) in [(0, 50), (74, 70), (100, 100), (9000, 150)] {
            assert_eq!(Settings { scale: saved, ..Settings::default() }.sane_scale(), used);
        }
    }
}

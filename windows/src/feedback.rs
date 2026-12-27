//! Only the short, visible lifetime of the badge needs a cursor sampling timer.
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const LIFETIME: u128 = 520;
const TIMER: usize = 1;

#[derive(Clone, Copy)]
struct Frame {
    start: Instant,
    dark: bool,
    draw: bool,
    animate: bool,
}

thread_local! {
    static FRAME: Cell<Option<Frame>> = const { Cell::new(None) };
}

pub struct Feedback(HWND);

impl Feedback {
    pub fn new() -> Self {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        Self(hwnd)
    }

    pub fn show(&self, dark: bool) {
        if self.0.is_null() {
            return;
        }
        unsafe {
            let mut motion: i32 = 1;
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut motion as *mut i32).cast(),
                0,
            );
            let draw = FRAME.get().is_none();
            FRAME.set(Some(Frame {
                start: Instant::now(),
                dark,
                draw,
                animate: motion != 0,
            }));
            if SetTimer(self.0, TIMER, 10, Some(tick)) == 0 {
                self.dismiss();
                return;
            }
            tick(self.0, 0, 0, 0);
            if FRAME.get().is_some() {
                ShowWindow(self.0, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn dismiss(&self) {
        if !self.0.is_null() {
            unsafe {
                hide(self.0);
            }
        }
    }
}

impl Drop for Feedback {
    fn drop(&mut self) {
        self.dismiss();
        if !self.0.is_null() {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
}

unsafe fn hide(hwnd: HWND) {
    FRAME.set(None);
    KillTimer(hwnd, TIMER);
    ShowWindow(hwnd, SW_HIDE);
}

fn axis(cursor: i32, min: i32, max: i32, offset: i32, size: i32) -> i32 {
    let target = if cursor + offset + size <= max {
        cursor + offset
    } else {
        cursor - offset - size
    };
    target.clamp(min, (max - size).max(min))
}

unsafe extern "system" fn tick(hwnd: HWND, _: u32, _: usize, _: u32) {
    let Some(frame) = FRAME.get() else {
        return;
    };
    let elapsed = frame.start.elapsed().as_millis();
    let mut cursor = POINT::default();
    if elapsed >= LIFETIME || GetCursorPos(&mut cursor) == 0 {
        hide(hwnd);
        return;
    }
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        hide(hwnd);
        return;
    }
    let mut dpi = 96;
    let mut dpi_y = 96;
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    let scale = dpi.clamp(96, 768) as f32 / 96.;
    let px = |v: f32| (v * scale).round() as i32;
    let size = px(16.);
    let area = info.rcMonitor;
    let position = POINT {
        x: axis(cursor.x, area.left, area.right, px(12.), size),
        y: axis(cursor.y, area.top, area.bottom, px(16.), size),
    };
    let ms = elapsed as f32;
    let progress = if frame.draw && frame.animate {
        1. - (1. - (ms / 140.).min(1.)).powi(3)
    } else {
        1.
    };
    let opacity = if frame.animate {
        ((520. - ms) / 110.).min(1.)
    } else {
        1.
    };
    if !render(hwnd, position, size, frame.dark, progress, opacity) {
        hide(hwnd);
    }
}

// Distance to a round-ended segment clipped to the current pen position.
fn stroke(x: f32, y: f32, dx: f32, dy: f32, amount: f32) -> f32 {
    let t = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., amount.clamp(0., 1.));
    ((x - t * dx).powi(2) + (y - t * dy).powi(2)).sqrt()
}

fn pixel(x: f32, y: f32, scale: f32, dark: bool, progress: f32) -> u32 {
    let zoom = 0.92 + 0.08 * progress;
    let (x, y) = (x / zoom, y / zoom);
    let radius = (x * x + y * y).sqrt();
    let smooth = |v: f32| (0.5 + v * scale).clamp(0., 1.);
    let alpha = smooth(7. - radius);
    let edge = smooth(radius - 6.25);
    let mut distance = stroke(x + 3.2, y - 0.05, 2.15, 2.15, progress / 0.33);
    if progress > 0.33 {
        distance = distance.min(stroke(
            x + 1.05,
            y - 2.2,
            4.35,
            -4.55,
            (progress - 0.33) / 0.67,
        ));
    }
    let ink = smooth(0.92 - distance);
    let (base, rim, check) = if dark {
        ([32., 36., 41.], [92., 100., 106.], [112., 237., 191.])
    } else {
        ([250., 252., 252.], [177., 191., 192.], [0., 120., 85.])
    };
    let channel = |i: usize| {
        let surface = base[i] * (1. - edge) + rim[i] * edge;
        (((surface * (1. - ink) + check[i] * ink) * alpha) + 0.5) as u32
    };
    (((255. * alpha + 0.5) as u32) << 24) | (channel(0) << 16) | (channel(1) << 8) | channel(2)
}

unsafe fn render(
    hwnd: HWND,
    at: POINT,
    size: i32,
    dark: bool,
    progress: f32,
    opacity: f32,
) -> bool {
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return false;
    }
    let mut bits = null_mut();
    let mut bitmap = BITMAPINFO::default();
    bitmap.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: size,
        biHeight: -size,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
    };
    let dib = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if dib.is_null() {
        DeleteDC(dc);
        return false;
    }
    let previous = SelectObject(dc, dib);
    let scale = size as f32 / 16.;
    for y in 0..size {
        for x in 0..size {
            let pos = |v: i32| (v as f32 + 0.5) / scale - 8.;
            bits.cast::<u32>().add((y * size + x) as usize).write(pixel(
                pos(x),
                pos(y),
                scale,
                dark,
                progress,
            ));
        }
    }
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (opacity * 255.) as u8,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &at,
        &SIZE { cx: size, cy: size },
        dc,
        &POINT::default(),
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(dc, previous);
    DeleteObject(dib);
    DeleteDC(dc);
    ok != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_cursor_one_to_one_including_negative_monitors() {
        for scale in 1..=3 {
            for x in -1700..-120 {
                assert_eq!(axis(x, -1920, 0, 12 * scale, 16 * scale), x + 12 * scale);
            }
        }
    }

    #[test]
    fn flips_only_the_axis_at_the_boundary() {
        assert_eq!(axis(972, 0, 1000, 12, 16), 984);
        assert_eq!(axis(973, 0, 1000, 12, 16), 945);
        assert_eq!(axis(25, 0, 600, 16, 16), 41);
        assert_eq!(axis(599, 0, 600, 16, 16), 567);
    }

    #[test]
    fn both_palettes_have_transparent_corners_and_an_opaque_check() {
        for dark in [true, false] {
            assert_eq!(pixel(7., 7., 1., dark, 1.), 0);
            assert_eq!(pixel(-1.05, 2.2, 1., dark, 1.) >> 24, 255);
            assert_ne!(
                pixel(-1.05, 2.2, 1., dark, 1.),
                pixel(-1.05, 2.2, 1., dark, 0.)
            );
        }
    }
}

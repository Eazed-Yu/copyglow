//! Capture the pointer once, so moving it never drags a confirmation across the screen.
use crate::preferences::Position;
use cpui_render::{Color, Font, Rect, Snapshot, Stroke};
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

const LIFETIME: u128 = 780;
const TIMER: usize = 1;
const WIDTH: f32 = 86.;
const HEIGHT: f32 = 44.;
const HOLD: u128 = 200;
const EXIT: u128 = 610;

struct Frame {
    start: Instant,
    dark: bool,
    at: POINT,
    scale: f32,
    animate: bool,
    settled: Option<Snapshot>,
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

    pub fn show(&self, dark: bool, position: Position) {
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
            self.dismiss();
            let Some((at, scale)) = pointer_position(position) else {
                return;
            };
            FRAME.set(Some(Frame {
                start: Instant::now(),
                dark,
                at,
                scale,
                settled: None,
                animate: motion != 0,
            }));
            if SetTimer(self.0, TIMER, 16, Some(tick)) == 0 {
                self.dismiss();
                return;
            }
            tick(self.0, 0, 0, 0);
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

fn origin(point: POINT, area: RECT, scale: f32, position: Position) -> POINT {
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h, gap) = (px(WIDTH), px(HEIGHT), px(20.));
    let left = point.x - gap - w;
    let right = point.x + gap;
    let above = point.y - gap - h;
    let below = point.y + gap;
    let (mut x, mut y) = (point.x - w / 2, point.y - h / 2);
    match position {
        Position::Right => x = if right + w <= area.right { right } else { left },
        Position::Left => x = if left >= area.left { left } else { right },
        Position::Above => y = if above >= area.top { above } else { below },
        Position::Below => {
            y = if below + h <= area.bottom {
                below
            } else {
                above
            }
        }
    }
    POINT {
        x: x.clamp(area.left, (area.right - w).max(area.left)),
        y: y.clamp(area.top, (area.bottom - h).max(area.top)),
    }
}

fn progress(ms: u128, start: u128, duration: f32) -> f32 {
    let t = (ms.saturating_sub(start) as f32 / duration).min(1.);
    t * t * (3. - 2. * t)
}

struct Motion {
    body: Rect,
    check: f32,
    exit: f32,
    alpha: u8,
}

fn motion(ms: u128) -> Motion {
    // The leading edge moves first. The trailing edge catches up on exit.
    let open = 1. - (1. - (ms as f32 / 165.).min(1.)).powi(3);
    let exit = progress(ms, EXIT, 170.);
    let left = 5. + 4. * open + 56. * exit;
    let right = 21. + 56. * open + 4. * exit;
    let height = 12. + 12. * open - 12. * exit;
    Motion {
        body: Rect::new(left, 22. - height / 2., right - left, height),
        check: progress(ms, 95, 105.),
        exit,
        alpha: (255. * progress(ms, 0, 68.) * (1. - progress(ms, 678, 102.))).round() as u8,
    }
}

fn confirmation(scale: f32, dark: bool, ms: u128, m: &Motion) -> Option<Snapshot> {
    let (fill, edge, ink, check) = if dark {
        (0x0a0a0a, 0x444444, 0xededed, 0x00dc82)
    } else {
        (0xffffff, 0xd4d4d4, 0x171717, 0x008a4e)
    };
    crate::ui::draw(
        (WIDTH * scale).round() as i32,
        (HEIGHT * scale).round() as i32,
        scale,
        |frame| {
            let b = m.body;
            let border = 1. / scale;
            frame.rounded(b, b.h / 2., Color::hex(edge));
            let inside = Rect::new(
                b.x + border,
                b.y + border,
                b.w - 2. * border,
                b.h - 2. * border,
            );
            frame.rounded(inside, inside.h / 2., Color::hex(fill));

            let font = Font::ui(11.5);
            let metrics = frame.metrics(font);
            let baseline = 22. + (metrics.ascent - metrics.descent) / 2.;
            // Move the word as one run; only opacity is staggered, preserving spacing.
            let dx = -5. * (1. - progress(ms, 18, 130.)) + 5. * progress(ms, EXIT, 125.);
            let mut x = (WIDTH - frame.measure(font, "已复制") - 12.) / 2.;
            for (i, glyph) in ["已", "复", "制"].iter().enumerate() {
                let enter = progress(ms, 18 + i as u128 * 23, 86.);
                let leave = progress(ms, EXIT + i as u128 * 20, 67.);
                let opacity = enter * (1. - leave);
                if opacity > 0. {
                    frame.text(
                        font,
                        (x + dx, baseline),
                        glyph,
                        Color::hex(ink).alpha(opacity),
                        inside,
                    );
                }
                x += frame.measure(font, glyph);
            }
            // Carry the check forward as the capsule slips away to the right.
            if m.check > 0. {
                x += 4.5 + 9. * m.exit;
                let a = (m.check * 3.).min(1.);
                let b = ((m.check * 3. - 1.) / 2.).max(0.);
                let path = [
                    Stroke::Line(x, 22., x + 2.5 * a, 22. + 2.5 * a),
                    Stroke::Line(x + 2.5, 24.5, x + 2.5 + 5. * b, 24.5 - 5.5 * b),
                ];
                frame.stroke(
                    &path[..if b > 0. { 2 } else { 1 }],
                    1.45,
                    Color::hex(check),
                    inside,
                );
            }
        },
    )
}

unsafe fn pointer_position(position: Position) -> Option<(POINT, f32)> {
    let mut anchor = POINT::default();
    if GetCursorPos(&mut anchor) == 0 {
        return None;
    }
    let monitor = MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
        return None;
    }
    let mut dpi = 96;
    let mut dpi_y = 96;
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    let scale = dpi.clamp(96, 768) as f32 / 96.;
    Some((origin(anchor, info.rcMonitor, scale, position), scale))
}

unsafe extern "system" fn tick(hwnd: HWND, _: u32, _: usize, _: u32) {
    let Some(mut frame) = FRAME.take() else {
        return;
    };
    let ms = frame.start.elapsed().as_millis();
    if ms >= LIFETIME {
        hide(hwnd);
        return;
    }
    let time = if frame.animate { ms } else { HOLD };
    let pose = motion(time);
    let settled = (HOLD..EXIT).contains(&time);
    let image = if settled { frame.settled.take() } else { None }
        .or_else(|| confirmation(frame.scale, frame.dark, time, &pose));
    let Some(image) = image else {
        hide(hwnd);
        return;
    };
    if !render(hwnd, frame.at, &image, pose.alpha) {
        hide(hwnd);
        return;
    }
    if settled {
        frame.settled = Some(image);
    }
    FRAME.set(Some(frame));
    if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

unsafe fn render(hwnd: HWND, at: POINT, image: &Snapshot, alpha: u8) -> bool {
    let (width, height) = (image.width as i32, image.height as i32);
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return false;
    }
    let mut bits = null_mut();
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let dib = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if dib.is_null() {
        DeleteDC(dc);
        return false;
    }
    let previous = SelectObject(dc, dib);
    // CPUI and UpdateLayeredWindow both use premultiplied BGRA.
    std::ptr::copy_nonoverlapping(
        image.pixels.as_ptr(),
        bits.cast::<u32>(),
        image.pixels.len(),
    );
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &at,
        &SIZE {
            cx: width,
            cy: height,
        },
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
    fn places_near_pointer_and_flips_at_monitor_edges() {
        let area = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        for scale in [1., 1.25, 2.] {
            let w = (WIDTH * scale).round() as i32;
            let h = (HEIGHT * scale).round() as i32;
            let gap = (20. * scale).round() as i32;
            let (x, y) = (-500, 400);
            for (position, expected) in [
                (Position::Right, (x + gap, y - h / 2)),
                (Position::Left, (x - gap - w, y - h / 2)),
                (Position::Above, (x - w / 2, y - gap - h)),
                (Position::Below, (x - w / 2, y + gap)),
            ] {
                let at = origin(POINT { x, y }, area, scale, position);
                assert_eq!((at.x, at.y), expected);
                for (x, y) in [(-1, 0), (-1920, 1079), (-1, 1079), (-1920, 0)] {
                    let at = origin(POINT { x, y }, area, scale, position);
                    assert!(at.x >= area.left && at.x + w <= area.right);
                    assert!(at.y >= area.top && at.y + h <= area.bottom);
                    match position {
                        Position::Right | Position::Left => {
                            assert_eq!(at.x, if x == -1 { x - gap - w } else { x + gap })
                        }
                        Position::Above | Position::Below => {
                            assert_eq!(at.y, if y == 0 { y + gap } else { y - gap - h })
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn capsule_moves_right_and_pauses_for_reading() {
        assert_eq!(motion(0).alpha, 0);
        assert_eq!(motion(95).check, 0.);
        assert_eq!(motion(HOLD).check, 1.);
        assert_eq!(motion(HOLD).body, Rect::new(9., 10., 68., 24.));
        assert_eq!(motion(HOLD).alpha, 255);
        assert_eq!(motion(HOLD).body, motion(EXIT).body);
        let mut last = motion(0).body;
        for ms in 1..=LIFETIME {
            let b = motion(ms).body;
            assert!(b.x >= last.x && b.x + b.w >= last.x + last.w - 0.001);
            assert!((b.y + b.h / 2. - 22.).abs() < 0.001);
            last = b;
        }
        assert_eq!(motion(LIFETIME).alpha, 0);
    }

    #[test]
    fn animation_fits_canvas_at_multiple_scales() {
        for scale in [1., 1.25, 1.5, 2.] {
            for dark in [false, true] {
                for ms in (0..LIFETIME).step_by(20) {
                    let pose = motion(ms);
                    let image = confirmation(scale, dark, ms, &pose).unwrap();
                    let width = image.width as usize;
                    assert!(image
                        .pixels
                        .chunks(width)
                        .all(|row| row[0] == 0 && row[width - 1] == 0));
                    assert!(image.pixels[..width].iter().all(|&p| p == 0));
                    assert!(image.pixels[image.pixels.len() - width..]
                        .iter()
                        .all(|&p| p == 0));
                    assert!(image.pixels.iter().any(|&p| p != 0));
                }
            }
        }
    }
}

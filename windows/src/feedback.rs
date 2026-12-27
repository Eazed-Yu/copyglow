//! Only the short, visible lifetime of the badge needs a cursor sampling timer.
use crate::preferences::Animation;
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

const LIFETIME: u128 = 580;
const FADE_MS: f32 = 130.0;
const CANVAS: f32 = 28.0;
const TIMER: usize = 1;

#[derive(Clone, Copy)]
struct Frame {
    start: Instant,
    dark: bool,
    draw: bool,
    animate: bool,
    animation: Animation,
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

    pub fn show(&self, dark: bool, animation: Animation) {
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
                animation,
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

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn ease_in_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * c
}

fn ease_out_expo(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    if c >= 1.0 {
        1.0
    } else {
        1.0 - 2.0f32.powf(-10.0 * c)
    }
}

fn ease_spring(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    if c >= 1.0 {
        1.0
    } else {
        1.0 - (-7.2 * c).exp() * (11.2 * c).cos()
    }
}

#[derive(Clone, Copy)]
struct RenderParams {
    dark: bool,
    animation: Animation,
    ms: f32,
    arriving: bool,
    animate: bool,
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
    let size = px(CANVAS);
    let area = info.rcMonitor;
    let position = POINT {
        x: axis(cursor.x, area.left, area.right, px(6.), size),
        y: axis(cursor.y, area.top, area.bottom, px(10.), size),
    };
    let ms = elapsed as f32;
    let fade = if frame.animate {
        ((ms - (LIFETIME as f32 - FADE_MS)) / FADE_MS).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut opacity = 1.0 - fade;
    if frame.animate && frame.draw && frame.animation == Animation::Lift {
        opacity *= (ms / 100.0).clamp(0.0, 1.0);
    }
    let params = RenderParams {
        dark: frame.dark,
        animation: frame.animation,
        ms,
        arriving: frame.draw,
        animate: frame.animate,
    };
    if !render(hwnd, position, size, params, opacity) {
        hide(hwnd);
    }
}

// Distance to a round-ended segment clipped to the current pen position.
fn stroke(x: f32, y: f32, dx: f32, dy: f32, amount: f32) -> f32 {
    let t = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., amount.clamp(0., 1.));
    ((x - t * dx).powi(2) + (y - t * dy).powi(2)).sqrt()
}

fn check_sdf(x: f32, y: f32, s: f32, progress: f32) -> f32 {
    if progress <= 0.0 {
        return 99.0;
    }
    let (ux, uy) = (x / s, y / s);
    let mut d = stroke(ux + 3.2, uy - 0.1, 2.2, 2.2, progress / 0.34);
    if progress > 0.34 {
        d = d.min(stroke(
            ux + 1.0,
            uy - 2.3,
            4.3,
            -4.3,
            (progress - 0.34) / 0.66,
        ));
    }
    d * s
}

fn rounded_box_sdf(x: f32, y: f32, half: f32, r: f32) -> f32 {
    let qx = x.abs() - (half - r);
    let qy = y.abs() - (half - r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

fn composite_over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    let da = dst[3].clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return [0.0; 4];
    }
    let blend = |i: usize| (src[i] * sa + dst[i] * da * (1.0 - sa)) / out_a;
    [blend(0), blend(1), blend(2), out_a]
}

fn draw_circle_badge(
    x: f32,
    y: f32,
    scale: f32,
    zoom: f32,
    check_progress: f32,
    base: [f32; 3],
    rim: [f32; 3],
    ink: [f32; 3],
) -> [f32; 4] {
    let (ux, uy) = (x / zoom, y / zoom);
    let radius = (ux * ux + uy * uy).sqrt();
    let smooth = |v: f32| (0.5 + v * scale * zoom).clamp(0.0, 1.0);
    let alpha = smooth(7.2 - radius);
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let edge = smooth(radius - 6.25);
    let c_ink = smooth(0.88 - check_sdf(ux, uy, 1.0, check_progress));
    let ch = |i: usize| {
        let surf = base[i] * (1.0 - edge) + rim[i] * edge;
        surf * (1.0 - c_ink) + ink[i] * c_ink
    };
    [ch(0), ch(1), ch(2), alpha]
}

fn pixel(x: f32, y: f32, scale: f32, p: RenderParams) -> u32 {
    let (base, rim, ink, accent) = if p.dark {
        (
            [24., 26., 32.],
            [56., 62., 74.],
            [56., 189., 248.],
            [56., 189., 248.],
        )
    } else {
        (
            [254., 254., 255.],
            [201., 212., 225.],
            [15., 23., 42.],
            [2., 132., 199.],
        )
    };
    let smooth = |v: f32| (0.5 + v * scale).clamp(0.0, 1.0);
    let fade = if p.animate {
        ((p.ms - (LIFETIME as f32 - FADE_MS)) / FADE_MS).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let rgba = if !p.animate {
        if p.animation == Animation::Dupe {
            let mut out = [0.0; 4];
            // Rear plate
            let db = rounded_box_sdf(x + 2.4, y + 2.4, 5.7, 3.1);
            let ab = smooth(-db) * 0.65;
            if ab > 0.0 {
                let eb = smooth(db + 0.85);
                let col = [
                    base[0] * (1.0 - eb) + rim[0] * eb,
                    base[1] * (1.0 - eb) + rim[1] * eb,
                    base[2] * (1.0 - eb) + rim[2] * eb,
                    ab,
                ];
                out = composite_over(out, col);
            }
            // Front plate
            let df = rounded_box_sdf(x - 2.2, y - 2.2, 5.7, 3.1);
            let af = smooth(-df);
            if af > 0.0 {
                let ef = smooth(df + 0.9);
                let ci = smooth(0.78 - check_sdf(x - 2.2, y - 2.2, 0.84, 1.0));
                let ch = |i: usize| {
                    let s = base[i] * (1.0 - ef) + rim[i] * ef;
                    s * (1.0 - ci) + ink[i] * ci
                };
                out = composite_over(out, [ch(0), ch(1), ch(2), af]);
            }
            out
        } else {
            draw_circle_badge(x, y, scale, 1.0, 1.0, base, rim, ink)
        }
    } else {
        match p.animation {
            Animation::Spring => {
                let t_in = if p.arriving {
                    (p.ms / 220.0).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let t_chk = if p.arriving {
                    ease_out_cubic((p.ms - 25.0) / 165.0)
                } else {
                    1.0
                };
                let zoom =
                    (0.72 + 0.28 * ease_spring(t_in)) * (1.0 - 0.10 * ease_in_cubic(fade));
                let dy = -3.0 * ease_in_cubic(fade);
                draw_circle_badge(x, y - dy, scale, zoom, t_chk, base, rim, ink)
            }
            Animation::Pulse => {
                let mut out = [0.0; 4];
                let t_ring = (p.ms / 360.0).clamp(0.0, 1.0);
                let ring_r = 6.5 + 6.5 * ease_out_expo(t_ring);
                let ring_alpha = 0.65 * (1.0 - ease_out_cubic(t_ring));
                if ring_alpha > 0.01 {
                    let half_w = 0.75 - 0.45 * t_ring;
                    let r_dist = ((x * x + y * y).sqrt() - ring_r).abs();
                    let ra = smooth(half_w - r_dist) * ring_alpha;
                    if ra > 0.0 {
                        out = [accent[0], accent[1], accent[2], ra];
                    }
                }
                let t_in = if p.arriving {
                    ease_out_expo(p.ms / 160.0)
                } else {
                    1.0
                };
                let t_chk = if p.arriving {
                    ease_out_cubic((p.ms - 20.0) / 145.0)
                } else {
                    1.0
                };
                let zoom = 0.86 + 0.14 * t_in;
                let badge = draw_circle_badge(x, y, scale, zoom, t_chk, base, rim, ink);
                composite_over(out, badge)
            }
            Animation::Lift => {
                let t_in = if p.arriving {
                    ease_out_expo(p.ms / 220.0)
                } else {
                    1.0
                };
                let t_chk = if p.arriving {
                    ease_out_cubic((p.ms - 25.0) / 175.0)
                } else {
                    1.0
                };
                let mut dy = if p.arriving { 6.5 * (1.0 - t_in) } else { 0.0 };
                dy -= 4.5 * ease_in_cubic(fade);
                draw_circle_badge(x, y - dy, scale, 1.0, t_chk, base, rim, ink)
            }
            Animation::Dupe => {
                let t_in = if p.arriving {
                    ease_spring(p.ms / 240.0)
                } else {
                    1.0
                };
                let t_chk = if p.arriving {
                    ease_out_cubic((p.ms - 40.0) / 165.0)
                } else {
                    1.0
                };
                let sep = t_in * (1.0 - 0.25 * ease_in_cubic(fade));
                let back_off = -2.4 * sep;
                let front_off = 2.2 * sep;
                let mut out = [0.0; 4];

                // Rear ghost plate
                let db = rounded_box_sdf(x - back_off, y - back_off, 5.7, 3.1);
                let ab = smooth(-db) * 0.62;
                if ab > 0.0 {
                    let eb = smooth(db + 0.85);
                    let col = [
                        base[0] * (1.0 - eb) + rim[0] * eb,
                        base[1] * (1.0 - eb) + rim[1] * eb,
                        base[2] * (1.0 - eb) + rim[2] * eb,
                        ab,
                    ];
                    out = composite_over(out, col);
                }

                // Front elevated ceramic plate
                let fx = x - front_off;
                let fy = y - front_off;
                let df = rounded_box_sdf(fx, fy, 5.7, 3.1);
                let af = smooth(-df);
                if af > 0.0 {
                    let ef = smooth(df + 0.9);
                    let ci = smooth(0.78 - check_sdf(fx, fy, 0.84, t_chk));
                    let ch = |i: usize| {
                        let s = base[i] * (1.0 - ef) + rim[i] * ef;
                        s * (1.0 - ci) + ink[i] * ci
                    };
                    out = composite_over(out, [ch(0), ch(1), ch(2), af]);
                }
                out
            }
        }
    };

    let a = rgba[3].clamp(0.0, 1.0);
    let premul = |c: f32| ((c * a + 0.5) as u32).min(255);
    (((255.0 * a + 0.5) as u32).min(255) << 24)
        | (premul(rgba[0]) << 16)
        | (premul(rgba[1]) << 8)
        | premul(rgba[2])
}

unsafe fn render(
    hwnd: HWND,
    at: POINT,
    size: i32,
    params: RenderParams,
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
    let scale = size as f32 / CANVAS;
    let half = CANVAS / 2.0;
    for y in 0..size {
        for x in 0..size {
            let pos = |v: i32| (v as f32 + 0.5) / scale - half;
            bits.cast::<u32>().add((y * size + x) as usize).write(pixel(
                pos(x),
                pos(y),
                scale,
                params,
            ));
        }
    }
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (opacity.clamp(0.0, 1.0) * 255.) as u8,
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
                assert_eq!(axis(x, -1920, 0, 6 * scale, 28 * scale), x + 6 * scale);
            }
        }
    }

    #[test]
    fn flips_only_the_axis_at_the_boundary() {
        assert_eq!(axis(966, 0, 1000, 6, 28), 972);
        assert_eq!(axis(967, 0, 1000, 6, 28), 933);
    }

    #[test]
    fn all_animations_render_with_transparent_corners() {
        for dark in [true, false] {
            for animation in [
                Animation::Spring,
                Animation::Pulse,
                Animation::Lift,
                Animation::Dupe,
            ] {
                let p = RenderParams {
                    dark,
                    animation,
                    ms: 260.0,
                    arriving: true,
                    animate: true,
                };
                assert_eq!(pixel(13.5, 13.5, 1., p), 0);
            }
        }
    }
}

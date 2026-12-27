//! Open, borderless spring-physics copy checkmark with squash-and-stretch.
use std::{
    cell::Cell,
    f32::consts::FRAC_PI_2,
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

const LIFETIME: u128 = 700;
const EXIT_START: f32 = 540.0;
const EXIT_MS: f32 = 160.0;
const CANVAS: f32 = 32.0;
const TIMER: usize = 1;

#[derive(Clone, Copy)]
struct Frame {
    start: Instant,
    dark: bool,
    arriving: bool,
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
            let arriving = FRAME.get().is_none();
            FRAME.set(Some(Frame {
                start: Instant::now(),
                dark,
                arriving,
                animate: motion != 0,
            }));
            if SetTimer(self.0, TIMER, 8, Some(tick)) == 0 {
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

// Analytical second-order damped harmonic oscillator (mass = 1).
fn spring_eval(t: f32, from: f32, target: f32, v0: f32, stiffness: f32, damping: f32) -> f32 {
    if t <= 0.0 {
        return from;
    }
    let x0 = from - target;
    let w0 = stiffness.sqrt();
    let zeta = damping / (2.0 * w0);
    if zeta < 1.0 {
        let wd = w0 * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * w0 * t).exp();
        let b = (v0 + zeta * w0 * x0) / wd;
        target + decay * (x0 * (wd * t).cos() + b * (wd * t).sin())
    } else {
        let decay = (-w0 * t).exp();
        target + decay * (x0 + (v0 + w0 * x0) * t)
    }
}

fn ease_out_quart(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv * inv
}

#[derive(Clone, Copy)]
struct Pose {
    dark: bool,
    sx: f32,
    sy: f32,
    cos_a: f32,
    sin_a: f32,
    dy: f32,
    stroke_p: f32,
    alpha: f32,
}

fn compute_pose(ms: f32, dark: bool, arriving: bool, animate: bool) -> Pose {
    if !animate {
        return Pose {
            dark,
            sx: 1.0,
            sy: 1.0,
            cos_a: 1.0,
            sin_a: 0.0,
            dy: 0.0,
            stroke_p: 1.0,
            alpha: 1.0,
        };
    }
    let t = ms / 1000.0;
    let (base_scale, stretch, angle, mut dy, stroke_p, mut alpha) = if arriving {
        (
            spring_eval(t, 0.22, 1.0, 16.5, 460.0, 15.2),
            spring_eval(t, 0.0, 0.0, 6.8, 390.0, 13.0),
            spring_eval(t, -0.36, 0.0, 8.5, 350.0, 13.5),
            spring_eval(t, 7.0, 0.0, -38.0, 380.0, 16.5),
            ease_out_quart(ms / 115.0),
            (ms / 45.0).clamp(0.0, 1.0),
        )
    } else {
        (
            spring_eval(t, 0.84, 1.0, 11.0, 440.0, 15.0),
            spring_eval(t, 0.0, 0.0, 4.8, 380.0, 13.5),
            spring_eval(t, -0.14, 0.0, 4.5, 340.0, 14.0),
            spring_eval(t, 1.8, 0.0, -16.0, 360.0, 16.0),
            1.0,
            1.0,
        )
    };

    let s_clamp = stretch.clamp(-0.35, 0.45);
    let mut sx = (base_scale / (1.0 + s_clamp * 0.85)).max(0.05);
    let mut sy = (base_scale * (1.0 + s_clamp)).max(0.05);

    if ms > EXIT_START {
        let u = ((ms - EXIT_START) / EXIT_MS).clamp(0.0, 1.0);
        let exit_scale = if u < 0.32 {
            let p = u / 0.32;
            1.0 + 0.085 * (p * FRAC_PI_2).sin()
        } else {
            let p = (u - 0.32) / 0.68;
            1.085 - 0.58 * p * p * p
        };
        sx *= exit_scale;
        sy *= exit_scale;
        dy -= 4.5 * u * u;
        alpha *= 1.0 - u.powf(1.55);
    }

    Pose {
        dark,
        sx,
        sy,
        cos_a: angle.cos(),
        sin_a: angle.sin(),
        dy,
        stroke_p,
        alpha: alpha.clamp(0.0, 1.0),
    }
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
        x: axis(cursor.x, area.left, area.right, px(4.), size),
        y: axis(cursor.y, area.top, area.bottom, px(8.), size),
    };
    let pose = compute_pose(elapsed as f32, frame.dark, frame.arriving, frame.animate);
    if !render(hwnd, position, size, pose) {
        hide(hwnd);
    }
}

// Distance to a round-ended segment clipped to the current pen position.
fn stroke(x: f32, y: f32, dx: f32, dy: f32, amount: f32) -> f32 {
    let t = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., amount.clamp(0., 1.));
    ((x - t * dx).powi(2) + (y - t * dy).powi(2)).sqrt()
}

fn check_sdf(x: f32, y: f32, progress: f32) -> f32 {
    if progress <= 0.0 {
        return 99.0;
    }
    // (-5.2, 0.4) -> (-1.5, 4.1) -> (5.6, -3.5)
    let mut d = stroke(x + 5.2, y - 0.4, 3.7, 3.7, progress / 0.335);
    if progress > 0.335 {
        d = d.min(stroke(
            x + 1.5,
            y - 4.1,
            7.1,
            -7.6,
            (progress - 0.335) / 0.665,
        ));
    }
    d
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

fn pixel(x: f32, y: f32, scale: f32, p: Pose) -> u32 {
    // Inverse transform from canvas space into checkmark local space
    let ty = y - p.dy;
    let rx = x * p.cos_a + ty * p.sin_a;
    let ry = -x * p.sin_a + ty * p.cos_a;
    let lx = rx / p.sx;
    let ly = ry / p.sy;

    let eff_scale = scale * p.sx.min(p.sy);
    let smooth = |v: f32| (0.5 + v * eff_scale).clamp(0.0, 1.0);

    let d = check_sdf(lx, ly, p.stroke_p);
    if d > 5.0 {
        return 0;
    }

    let (ink_a, ink_b, glow_rgb, glow_strength) = if p.dark {
        (
            [51., 218., 199.],
            [93., 195., 255.],
            [56., 190., 250.],
            0.34,
        )
    } else {
        (
            [14., 178., 166.],
            [37., 143., 245.],
            [255., 255., 255.],
            0.62,
        )
    };

    let mut out = [0.0; 4];

    // Soft diffused aura (no border, no enclosed shape)
    let glow_a = (-(d * d) / 4.2).exp() * glow_strength;
    if glow_a > 0.004 {
        out = [glow_rgb[0], glow_rgb[1], glow_rgb[2], glow_a];
    }

    // Crisp open checkmark stroke with aqua-mint -> sky-blue gradient
    let core_a = smooth(1.28 - d);
    if core_a > 0.0 {
        let g = ((lx + 5.2) / 10.8).clamp(0.0, 1.0);
        let col = [
            ink_a[0] + (ink_b[0] - ink_a[0]) * g,
            ink_a[1] + (ink_b[1] - ink_a[1]) * g,
            ink_a[2] + (ink_b[2] - ink_a[2]) * g,
            core_a,
        ];
        out = composite_over(out, col);

        // Subtle porcelain-white upper specular ridge
        let d_hi = check_sdf(lx + 0.15, ly + 0.35, p.stroke_p);
        let hi_a = smooth(0.45 - d_hi) * if p.dark { 0.45 } else { 0.34 };
        if hi_a > 0.0 {
            out = composite_over(out, [255., 255., 255., hi_a]);
        }
    }

    let a = out[3].clamp(0.0, 1.0);
    let premul = |c: f32| ((c * a + 0.5) as u32).min(255);
    (((255.0 * a + 0.5) as u32).min(255) << 24)
        | (premul(out[0]) << 16)
        | (premul(out[1]) << 8)
        | premul(out[2])
}

unsafe fn render(hwnd: HWND, at: POINT, size: i32, pose: Pose) -> bool {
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
            bits.cast::<u32>()
                .add((y * size + x) as usize)
                .write(pixel(pos(x), pos(y), scale, pose));
        }
    }
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (pose.alpha * 255.) as u8,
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
    fn spring_overshoots_and_settles_for_juicy_feel() {
        let peak = (1..200)
            .map(|ms| spring_eval(ms as f32 / 1000.0, 0.22, 1.0, 16.5, 460.0, 15.2))
            .fold(0.0f32, f32::max);
        assert!(peak > 1.20, "expected noticeable spring overshoot, got {peak}");
        let settled = spring_eval(0.55, 0.22, 1.0, 16.5, 460.0, 15.2);
        assert!((settled - 1.0).abs() < 0.05);
    }

    #[test]
    fn open_checkmark_has_transparent_corners_and_opaque_core() {
        for dark in [true, false] {
            let pose = compute_pose(300.0, dark, true, false);
            assert_eq!(pixel(15.0, 15.0, 1., pose), 0);
            assert!(pixel(-1.5, 4.1, 1., pose) >> 24 > 240);
        }
    }
}

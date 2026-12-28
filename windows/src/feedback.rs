//! Capture the pointer once, so moving it never drags a confirmation across the screen.
use crate::preferences::{Position, Style};
use cpui_render::{
    Color, ColorStop, Font, Frame, GradientShape, LineCap, LineJoin, Path, Rect, Snapshot, Stroke,
    StrokeStyle,
};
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
const HEIGHT: f32 = 44.;
const HOLD: u128 = 200;
const EXIT: u128 = 610;

struct Playback {
    start: Instant,
    dark: bool,
    style: Style,
    at: POINT,
    scale: f32,
    animate: bool,
    settled: Option<Snapshot>,
}

thread_local! {
    static FRAME: Cell<Option<Playback>> = const { Cell::new(None) };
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

    pub fn show(&self, dark: bool, position: Position, style: Style) {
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
            let Some((at, scale)) = pointer_position(position, style) else {
                return;
            };
            FRAME.set(Some(Playback {
                start: Instant::now(),
                dark,
                style,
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

fn origin(point: POINT, area: RECT, scale: f32, position: Position, style: Style) -> POINT {
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h, gap) = (px(width(style)), px(HEIGHT), px(20.));
    let left = point.x - gap - w;
    let right = point.x + gap;
    let above = point.y - gap - h;
    let below = point.y + gap;
    let (mut x, mut y) = (point.x - px(visual_center(style)), point.y - h / 2);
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

fn motion(ms: u128, style: Style) -> Motion {
    // The leading edge moves first. The trailing edge catches up on exit.
    let open = 1. - (1. - (ms as f32 / 165.).min(1.)).powi(3);
    let exit = progress(ms, EXIT, 170.);
    let travel = width(style) - 30.;
    let left = 5. + 4. * open + travel * exit;
    let right = 21. + travel * open + 4. * exit;
    let height = 12. + 12. * open - 12. * exit;
    Motion {
        body: Rect::new(left, 22. - height / 2., right - left, height),
        check: progress(ms, 95, 105.),
        exit,
        alpha: (255. * progress(ms, 0, 68.) * (1. - progress(ms, 678, 102.))).round() as u8,
    }
}

/// Canvas width. Both capsules keep a 9 DIP margin, so the gap to the pointer is the same.
fn width(style: Style) -> f32 {
    match style {
        Style::Flat => 86.,
        Style::Glossy => 61.,
    }
}

/// Where the eye finds the middle of the capsule. In "已复制 ✓" the word outweighs the thin check,
/// so it sits just right of the word's center (37) and left of the capsule's (43). A lone check
/// is centered.
fn visual_center(style: Style) -> f32 {
    match style {
        Style::Flat => 40.,
        Style::Glossy => 30.5,
    }
}

fn confirmation(scale: f32, dark: bool, style: Style, ms: u128, m: &Motion) -> Option<Snapshot> {
    crate::ui::draw(
        (width(style) * scale).round() as i32,
        (HEIGHT * scale).round() as i32,
        scale,
        |frame| match style {
            Style::Flat => flat(frame, (0., 0.), m, dark, ms),
            Style::Glossy => glossy(frame, m.body, m.check, dark),
        },
    )
}

/// The settled capsule with its top left corner at `at`, for the settings window.
pub fn sample(frame: &mut Frame<'_>, at: (f32, f32), dark: bool, style: Style) {
    let mut m = motion(HOLD, style);
    let canvas = (at.0 - m.body.x, at.1 - m.body.y);
    m.body = Rect::new(at.0, at.1, m.body.w, m.body.h);
    match style {
        Style::Flat => flat(frame, canvas, &m, dark, HOLD),
        Style::Glossy => glossy(frame, m.body, m.check, dark),
    }
}

/// The green glass capsule from the app icon, holding only a check.
fn glossy(frame: &mut Frame<'_>, b: Rect, check: f32, dark: bool) {
    let border = 1. / frame.scale();
    let inside = b.inset(border, border);
    // Everything scales with the height, so the shadow stays on the canvas while moving.
    let k = b.h / 24.;
    let shadow = Color::hex(if dark { 0x000000 } else { 0x1f5c43 });
    let strength = if dark { 0.55 } else { 0.34 };
    frame.shadow(b, b.h / 2., 5. * k, 2. * k, shadow.alpha(strength), None);
    frame.rounded(b, b.h / 2., Color::hex(0x4c9a77));
    let glass = [
        ColorStop::new(Color::hex(0x8bcca4), 0.),
        ColorStop::new(Color::hex(0x70bd8e), 0.5),
        ColorStop::new(Color::hex(0x55aa88), 1.),
    ];
    let slant = GradientShape::Linear(115.);
    frame.fill_gradient(inside, inside.h / 2., slant, &glass, inside);
    let white = Color::hex(0xffffff);
    // Fade within the full capsule: a shorter box would clamp the radius and spill at the corners.
    let shine = [
        ColorStop::new(white.alpha(0.24), 0.),
        ColorStop::new(white.alpha(0.), 0.6),
    ];
    let down = GradientShape::Linear(180.);
    frame.fill_gradient(inside, inside.h / 2., down, &shine, inside);
    let rim = inside.inset(0.5, 0.5);
    let line = StrokeStyle::new(0.8);
    frame.stroke_rounded(rim, rim.h / 2., line, white.alpha(0.3), inside);

    if check > 0. {
        let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
        let down = (check * 3.).min(1.);
        let up = ((check * 3. - 1.) / 2.).max(0.);
        let mut mark = |drop: f32, color| {
            let at = |x: f32, y: f32| (cx + x * k, cy + (y + drop) * k);
            let mut path = Path::new();
            let (start, bend) = (at(-6.4, 0.2), at(-6.4 + 4.2 * down, 0.2 + 4.2 * down));
            path.move_to(start.0, start.1).line_to(bend.0, bend.1);
            if up > 0. {
                let end = at(-2.2 + 8.6 * up, 4.4 - 8.8 * up);
                path.line_to(end.0, end.1);
            }
            let pen = StrokeStyle::new(3. * k)
                .cap(LineCap::Round)
                .join(LineJoin::Round);
            frame.stroke_path(&path, pen, color, inside);
        };
        // A soft lip lifts the check off the glass.
        mark(1.3, Color::hex(0x1f6347).alpha(0.16));
        mark(0.7, Color::hex(0x1f6347).alpha(0.3));
        mark(0., Color::hex(0xf6fcf8));
    }
}

fn flat(frame: &mut Frame<'_>, canvas: (f32, f32), m: &Motion, dark: bool, ms: u128) {
    let (fill, edge, ink, check) = if dark {
        (0x0a0a0a, 0x444444, 0xededed, 0x00dc82)
    } else {
        (0xffffff, 0xd4d4d4, 0x171717, 0x008a4e)
    };
    let b = m.body;
    let border = 1. / frame.scale();
    let inside = b.inset(border, border);
    frame.rounded(b, b.h / 2., Color::hex(edge));
    frame.rounded(inside, inside.h / 2., Color::hex(fill));

    let font = Font::ui(11.5);
    let metrics = frame.metrics(font);
    let middle = canvas.1 + 22.;
    let baseline = middle + (metrics.ascent - metrics.descent) / 2.;
    // Move the word as one run; only opacity is staggered, preserving spacing.
    let dx = -5. * (1. - progress(ms, 18, 130.)) + 5. * progress(ms, EXIT, 125.);
    let word = frame.measure(font, "已复制");
    let mut x = canvas.0 + (width(Style::Flat) - word - 12.) / 2.;
    for (i, glyph) in ["已", "复", "制"].iter().enumerate() {
        let enter = progress(ms, 18 + i as u128 * 23, 86.);
        let leave = progress(ms, EXIT + i as u128 * 20, 67.);
        let opacity = enter * (1. - leave);
        if opacity > 0. {
            let color = Color::hex(ink).alpha(opacity);
            frame.text(font, (x + dx, baseline), glyph, color, inside);
        }
        x += frame.measure(font, glyph);
    }
    // Carry the check forward as the capsule slips away to the right.
    if m.check > 0. {
        x += 4.5 + 9. * m.exit;
        let a = (m.check * 3.).min(1.);
        let b = ((m.check * 3. - 1.) / 2.).max(0.);
        let path = [
            Stroke::Line(x, middle, x + 2.5 * a, middle + 2.5 * a),
            Stroke::Line(
                x + 2.5,
                middle + 2.5,
                x + 2.5 + 5. * b,
                middle + 2.5 - 5.5 * b,
            ),
        ];
        let shapes = &path[..if b > 0. { 2 } else { 1 }];
        frame.stroke(shapes, 1.45, Color::hex(check), inside);
    }
}

/// Center of mass of the cursor relative to its hotspot. Ignores padding and faint shadows.
fn center_offset(pixels: &[u32], width: usize, hotspot: (u32, u32)) -> Option<(i32, i32)> {
    let (mut x, mut y, mut n) = (0, 0, 0);
    for (i, pixel) in pixels.iter().enumerate() {
        if pixel >> 24 >= 128 {
            x += 2 * (i % width) as i64 + 1;
            y += 2 * (i / width) as i64 + 1;
            n += 1;
        }
    }
    let center = |sum: i64, hot: u32| ((sum + n) / (2 * n)) as i32 - hot as i32;
    (n > 0).then(|| (center(x, hotspot.0), center(y, hotspot.1)))
}

unsafe fn cursor_offset(cursor: HCURSOR) -> Option<(i32, i32)> {
    let mut icon = ICONINFO::default();
    if GetIconInfo(cursor, &mut icon) == 0 {
        return None;
    }
    let result = cursor_pixels(&icon);
    for bitmap in [icon.hbmColor, icon.hbmMask] {
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
    }
    result
}

unsafe fn cursor_pixels(icon: &ICONINFO) -> Option<(i32, i32)> {
    let hotspot = (icon.xHotspot, icon.yHotspot);
    let mono = icon.hbmColor.is_null();
    let bitmap = if mono { icon.hbmMask } else { icon.hbmColor };
    let mut bm = BITMAP::default();
    if GetObjectW(
        bitmap,
        size_of::<BITMAP>() as i32,
        (&mut bm as *mut BITMAP).cast(),
    ) == 0
        || !(1..=1024).contains(&bm.bmWidth)
        || !(1..=2048).contains(&bm.bmHeight)
    {
        return None;
    }
    let width = bm.bmWidth as usize;
    let mut pixels = vec![0u32; width * bm.bmHeight as usize];
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: bm.bmWidth,
            biHeight: -bm.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return None;
    }
    let lines = GetDIBits(
        dc,
        bitmap,
        0,
        bm.bmHeight as u32,
        pixels.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    if lines != bm.bmHeight {
        return None;
    }
    if mono {
        // Monochrome cursors store AND and XOR masks stacked vertically.
        let half = pixels.len() / 2;
        let (and, xor) = pixels.split_at_mut(half);
        for (a, x) in and.iter_mut().zip(xor) {
            *a = if (!*a | *x) & 0xffffff != 0 {
                u32::MAX
            } else {
                0
            };
        }
        center_offset(and, width, hotspot)
    } else {
        center_offset(&pixels, width, hotspot)
    }
}

unsafe fn pointer_position(position: Position, style: Style) -> Option<(POINT, f32)> {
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
    let mut cursor = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorInfo(&mut cursor) != 0 && cursor.flags == CURSOR_SHOWING {
        // Both the hotspot and the bitmap are already in physical pixels.
        let (dx, dy) = cursor_offset(cursor.hCursor).unwrap_or_default();
        // Align across the chosen direction only, so the gap still starts at the hotspot.
        match position {
            Position::Left | Position::Right => anchor.y += dy,
            Position::Above | Position::Below => anchor.x += dx,
        }
    }
    Some((
        origin(anchor, info.rcMonitor, scale, position, style),
        scale,
    ))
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
    let pose = motion(time, frame.style);
    let settled = (HOLD..EXIT).contains(&time);
    let image = if settled { frame.settled.take() } else { None }
        .or_else(|| confirmation(frame.scale, frame.dark, frame.style, time, &pose));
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

    #[cfg(windows)]
    #[test]
    fn system_arrow_center_is_below_and_right_of_its_tip() {
        unsafe {
            let arrow = LoadCursorW(null_mut(), IDC_ARROW);
            let (x, y) = cursor_offset(arrow).unwrap();
            assert!(x > 0 && y > x);
        }
    }

    #[test]
    fn centers_on_visible_pixels_not_hotspot_or_transparent_padding() {
        let mut pixels = vec![0; 32 * 32];
        for y in 2..22 {
            pixels[y * 32 + 4] = 0xff000000;
        }
        pixels[29 * 32] = 0x30000000;
        assert_eq!(center_offset(&pixels, 32, (4, 2)), Some((1, 10)));
        assert_eq!(center_offset(&pixels, 32, (5, 12)), Some((0, 0)));
        assert_eq!(center_offset(&[0; 32], 32, (0, 0)), None);
    }

    #[test]
    fn places_near_pointer_and_flips_at_monitor_edges() {
        let area = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        for (scale, style) in [
            (1., Style::Flat),
            (1.25, Style::Glossy),
            (2., Style::Flat),
            (2., Style::Glossy),
        ] {
            let w = (width(style) * scale).round() as i32;
            let h = (HEIGHT * scale).round() as i32;
            let gap = (20. * scale).round() as i32;
            let center = (visual_center(style) * scale).round() as i32;
            let (x, y) = (-500, 400);
            for (position, expected) in [
                (Position::Right, (x + gap, y - h / 2)),
                (Position::Left, (x - gap - w, y - h / 2)),
                (Position::Above, (x - center, y - gap - h)),
                (Position::Below, (x - center, y + gap)),
            ] {
                let at = origin(POINT { x, y }, area, scale, position, style);
                assert_eq!((at.x, at.y), expected);
                for (x, y) in [(-1, 0), (-1920, 1079), (-1, 1079), (-1920, 0)] {
                    let at = origin(POINT { x, y }, area, scale, position, style);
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
        for (style, w) in [(Style::Flat, 68.), (Style::Glossy, 43.)] {
            assert_eq!(motion(0, style).alpha, 0);
            assert_eq!(motion(95, style).check, 0.);
            assert_eq!(motion(HOLD, style).check, 1.);
            assert_eq!(motion(HOLD, style).body, Rect::new(9., 10., w, 24.));
            assert_eq!(motion(HOLD, style).alpha, 255);
            assert_eq!(motion(HOLD, style).body, motion(EXIT, style).body);
            let mut last = motion(0, style).body;
            for ms in 1..=LIFETIME {
                let b = motion(ms, style).body;
                assert!(b.x >= last.x && b.x + b.w >= last.x + last.w - 0.001);
                assert!((b.y + b.h / 2. - 22.).abs() < 0.001);
                last = b;
            }
            assert_eq!(motion(LIFETIME, style).alpha, 0);
        }
    }

    #[test]
    fn animation_fits_canvas_at_multiple_scales() {
        for scale in [1., 1.25, 1.5, 2.] {
            for (dark, style) in [
                (false, Style::Flat),
                (true, Style::Flat),
                (false, Style::Glossy),
                (true, Style::Glossy),
            ] {
                for ms in (0..LIFETIME).step_by(20) {
                    let pose = motion(ms, style);
                    let image = confirmation(scale, dark, style, ms, &pose).unwrap();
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

    #[test]
    fn visual_center_matches_the_drawn_ink() {
        let scale = 4.;
        let image =
            confirmation(scale, false, Style::Flat, HOLD, &motion(HOLD, Style::Flat)).unwrap();
        let (mut sum, mut mass) = (0., 0.);
        for (i, pixel) in image.pixels.iter().enumerate() {
            let (x, y) = (i % image.width as usize, i / image.width as usize);
            // Look inside the border, where everything that is not white is ink.
            if (12. ..74.).contains(&(x as f32 / scale))
                && (13. ..31.).contains(&(y as f32 / scale))
            {
                let ink = 255. - (pixel >> 8 & 255) as f32;
                sum += ink * (x as f32 + 0.5) / scale;
                mass += ink;
            }
        }
        let center = sum / mass;
        assert!(
            (center - visual_center(Style::Flat)).abs() < 1.5,
            "{center}"
        );
    }
}

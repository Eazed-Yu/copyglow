//! Capture the pointer once, so moving it never drags a confirmation across the screen.
use crate::preferences::{Content, Position, Preferences, Style};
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
        System::Threading::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const LIFETIME: u128 = 780;
const HEIGHT: f32 = 44.;
const HOLD: u128 = 200;
const EXIT: u128 = 610;

struct Playback {
    start: Instant,
    dark: bool,
    prefs: Preferences,
    at: POINT,
    scale: f32,
    animate: bool,
    hz: u32,
    surface: Option<Surface>,
}

pub struct Feedback {
    hwnd: HWND,
    timer: HANDLE,
    frame: Cell<Option<Playback>>,
}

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
        // A one-shot waitable timer avoids WM_TIMER's 10 ms minimum without changing
        // the system timer resolution. Older Windows versions support the ordinary timer.
        let timer = unsafe {
            let create = |flags| CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS);
            let handle = create(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION);
            if handle.is_null() {
                create(0)
            } else {
                handle
            }
        };
        Self {
            hwnd,
            timer,
            frame: Cell::new(None),
        }
    }

    pub fn timer(&self) -> HANDLE {
        self.timer
    }

    pub fn show(&self, dark: bool, prefs: Preferences) {
        if self.hwnd.is_null() || self.timer.is_null() {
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
            let Some((at, scale, hz)) = pointer_position(prefs) else {
                self.dismiss();
                return;
            };
            self.frame.set(Some(Playback {
                start: Instant::now(),
                dark,
                prefs,
                at,
                scale,
                hz,
                surface: None,
                animate: motion != 0,
            }));
            self.tick();
        }
    }

    pub fn tick(&self) {
        let Some(mut frame) = self.frame.take() else {
            return;
        };
        let elapsed = frame.start.elapsed();
        let ms = elapsed.as_millis();
        if ms >= LIFETIME {
            self.dismiss();
            return;
        }
        let time = if frame.animate { ms } else { HOLD };
        let pose = motion(time, frame.prefs.content);
        let Some(image) = confirmation(
            frame.scale,
            frame.dark,
            frame.prefs.style,
            frame.prefs.content,
            time,
            &pose,
        ) else {
            self.dismiss();
            return;
        };
        let alpha = ((pose.alpha as u32 * frame.prefs.opacity + 50) / 100) as u8;
        unsafe {
            if frame.surface.is_none() {
                frame.surface = Surface::new(&image);
            }
            if !frame
                .surface
                .as_mut()
                .is_some_and(|surface| surface.present(self.hwnd, frame.at, &image, alpha))
            {
                self.dismiss();
                return;
            }
            if IsWindowVisible(self.hwnd) == 0 {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            // Keep the layered window intact throughout the hold. Schedule against elapsed
            // time to skip missed frames instead of accumulating rendering latency.
            let now = frame.start.elapsed().as_micros();
            let next = next_frame(now, ms, frame.hz, frame.animate);
            let due = -(next.saturating_sub(now).max(1) as i64 * 10);
            if SetWaitableTimer(self.timer, &due, 0, None, null(), 0) == 0 {
                self.dismiss();
                return;
            }
        }
        self.frame.set(Some(frame));
    }

    pub fn dismiss(&self) {
        self.frame.set(None);
        unsafe {
            if !self.timer.is_null() {
                CancelWaitableTimer(self.timer);
            }
            if !self.hwnd.is_null() {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

fn next_frame(now_us: u128, drawn_ms: u128, hz: u32, animate: bool) -> u128 {
    if !animate {
        return LIFETIME * 1000;
    }
    if (HOLD..EXIT).contains(&drawn_ms) {
        return EXIT * 1000;
    }
    let hz = hz as u128;
    let next = (now_us * hz / 1_000_000 + 1) * 1_000_000;
    let limit = if drawn_ms < HOLD { HOLD } else { LIFETIME };
    next.div_ceil(hz).min(limit * 1000)
}

impl Drop for Feedback {
    fn drop(&mut self) {
        self.dismiss();
        unsafe {
            if !self.timer.is_null() {
                CloseHandle(self.timer);
            }
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

fn origin(
    point: POINT,
    area: RECT,
    scale: f32,
    gap: i32,
    position: Position,
    content: Content,
) -> POINT {
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(width(content)), px(HEIGHT));
    let left = point.x - gap - w;
    let right = point.x + gap;
    let above = point.y - gap - h;
    let below = point.y + gap;
    let (mut x, mut y) = (point.x - px(visual_center(content)), point.y - h / 2);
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

fn motion(ms: u128, content: Content) -> Motion {
    // The leading edge moves first. The trailing edge catches up on exit.
    let open = 1. - (1. - (ms as f32 / 165.).min(1.)).powi(3);
    let exit = progress(ms, EXIT, 170.);
    let travel = width(content) - 30.;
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
fn width(content: Content) -> f32 {
    match content {
        Content::Both => 86.,
        Content::Icon => 61.,
        Content::Text => 74.,
    }
}

// Only the combined label needs an optical correction for the thin check.
fn visual_center(content: Content) -> f32 {
    if content == Content::Both {
        40.
    } else {
        width(content) / 2.
    }
}

fn confirmation(
    scale: f32,
    dark: bool,
    style: Style,
    content: Content,
    ms: u128,
    m: &Motion,
) -> Option<Snapshot> {
    crate::ui::draw(
        (width(content) * scale).round() as i32,
        (HEIGHT * scale).round() as i32,
        scale,
        |frame| paint(frame, m, dark, style, content, ms),
    )
}

// Render at the selected size without changing the device scale of other controls.
pub fn sample(frame: &mut Frame<'_>, dark: bool, prefs: Preferences) {
    let dpi = frame.scale();
    let scale = dpi * prefs.size as f32 / 100.;
    let m = motion(HOLD, prefs.content);
    let shift = (
        (20. * dpi - m.body.x * scale).round() as i32,
        (80. * dpi - 22. * scale).round() as i32,
    );
    let clip = (
        0,
        (52. * dpi) as i32,
        (200. * dpi) as i32,
        (114. * dpi) as i32,
    );
    frame.transformed(scale, shift, clip, |frame| {
        paint(frame, &m, dark, prefs.style, prefs.content, HOLD);
    });
}

fn glossy(frame: &mut Frame<'_>, b: Rect, dark: bool) {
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
}

fn paint(frame: &mut Frame<'_>, m: &Motion, dark: bool, style: Style, content: Content, ms: u128) {
    let b = m.body;
    let border = 1. / frame.scale();
    let inside = b.inset(border, border);
    let (ink, check) = match style {
        Style::Flat => {
            let (fill, edge, ink, check) = if dark {
                (0x0a0a0a, 0x444444, 0xededed, 0x00dc82)
            } else {
                (0xffffff, 0xd4d4d4, 0x171717, 0x008a4e)
            };
            frame.rounded(b, b.h / 2., Color::hex(edge));
            frame.rounded(inside, inside.h / 2., Color::hex(fill));
            (ink, check)
        }
        Style::Glossy => {
            glossy(frame, b, dark);
            (0x103e2d, 0xf6fcf8)
        }
        Style::Linear => {
            let radius = b.h / 3.;
            let ramp = |a, b| {
                [
                    ColorStop::new(Color::hex(a), 0.),
                    ColorStop::new(Color::hex(b), 1.),
                ]
            };
            let direction = GradientShape::Linear(110.);
            frame.fill_gradient(b, radius, direction, &ramp(0x8dc8c4, 0x424c53), b);
            frame.fill_gradient(
                inside,
                radius - border,
                direction,
                &ramp(0x303e43, 0x13171a),
                inside,
            );
            (0xf2fafa, 0x79eedb)
        }
        Style::Vercel => {
            let (fill, ink) = if dark {
                (0xffffff, 0x101010)
            } else {
                (0x080808, 0xffffff)
            };
            frame.rounded(b, b.h / 5., Color::hex(fill));
            (ink, ink)
        }
        Style::Discord => {
            frame.rounded(b, b.h / 2., Color::hex(0x005d85));
            let face = Rect::new(b.x, b.y, b.w, b.h * 0.92);
            frame.rounded(face, face.h / 2., Color::hex(0x0084b8));
            (0xffffff, 0xffffff)
        }
    };
    if content == Content::Icon {
        if m.check <= 0. {
            return;
        }
        let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
        let k = b.h / 24.;
        let down = (m.check * 3.).min(1.);
        let up = ((m.check * 3. - 1.) / 2.).max(0.);
        let mut mark = |drop: f32, color| {
            let mut path = Path::new();
            let y = cy + drop * k;
            path.move_to(cx - 5. * k, y)
                .line_to(cx + (-5. + 3.3 * down) * k, y + 3.3 * down * k);
            if up > 0. {
                path.line_to(cx + (-1.7 + 6.7 * up) * k, y + (3.3 - 6.8 * up) * k);
            }
            let pen = StrokeStyle::new(2. * k)
                .cap(LineCap::Round)
                .join(LineJoin::Round);
            frame.stroke_path(&path, pen, color, inside);
        };
        if style == Style::Glossy {
            mark(0.8, Color::hex(0x1f6347).alpha(0.35));
        }
        mark(0., Color::hex(check));
        return;
    }

    let font = Font::ui(11.5);
    let metrics = frame.metrics(font);
    let middle = 22.;
    let baseline = middle + (metrics.ascent - metrics.descent) / 2.;
    // Move the word as one run; only opacity is staggered, preserving spacing.
    let dx = -5. * (1. - progress(ms, 18, 130.)) + 5. * progress(ms, EXIT, 125.);
    let word = frame.measure(font, "已复制");
    let check_space = if content == Content::Both { 12. } else { 0. };
    let mut x = (width(content) - word - check_space) / 2.;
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
    if content == Content::Both && m.check > 0. {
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

unsafe fn pointer_position(prefs: Preferences) -> Option<(POINT, f32, u32)> {
    let position = prefs.position;
    let mut anchor = POINT::default();
    if GetCursorPos(&mut anchor) == 0 {
        return None;
    }
    let monitor = MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if monitor.is_null() || GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
        return None;
    }
    let mut mode = DEVMODEW::default();
    mode.dmSize = size_of::<DEVMODEW>() as u16;
    let hz = if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
        && mode.dmDisplayFrequency > 1
    {
        mode.dmDisplayFrequency.min(144)
    } else {
        60
    };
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
    let gap = (20. * scale).round() as i32;
    let scale = scale * prefs.size as f32 / 100.;
    Some((
        origin(
            anchor,
            info.monitorInfo.rcMonitor,
            scale,
            gap,
            position,
            prefs.content,
        ),
        scale,
        hz,
    ))
}

// One DIB per animation. Keep it selected while the layered window is playing.
struct Surface {
    dc: HDC,
    dib: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u32,
    size: SIZE,
}

impl Surface {
    unsafe fn new(image: &Snapshot) -> Option<Self> {
        let (width, height) = (image.width as i32, image.height as i32);
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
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
            return None;
        }
        let previous = SelectObject(dc, dib);
        if previous.is_null() {
            DeleteObject(dib);
            DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            dib,
            previous,
            bits: bits.cast(),
            size: SIZE {
                cx: width,
                cy: height,
            },
        })
    }

    unsafe fn present(&mut self, hwnd: HWND, at: POINT, image: &Snapshot, alpha: u8) -> bool {
        if image.width as i32 != self.size.cx
            || image.height as i32 != self.size.cy
            || image.pixels.len() != image.width as usize * image.height as usize
        {
            return false;
        }
        // CPUI and UpdateLayeredWindow both use premultiplied BGRA.
        std::ptr::copy_nonoverlapping(image.pixels.as_ptr(), self.bits, image.pixels.len());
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
            &self.size,
            self.dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        );
        ok != 0
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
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
        for (scale, content) in [
            (1., Content::Both),
            (1.25, Content::Icon),
            (2., Content::Text),
            (2., Content::Icon),
        ] {
            let w = (width(content) * scale).round() as i32;
            let h = (HEIGHT * scale).round() as i32;
            let gap = (20. * scale).round() as i32;
            let center = (visual_center(content) * scale).round() as i32;
            let (x, y) = (-500, 400);
            for (position, expected) in [
                (Position::Right, (x + gap, y - h / 2)),
                (Position::Left, (x - gap - w, y - h / 2)),
                (Position::Above, (x - center, y - gap - h)),
                (Position::Below, (x - center, y + gap)),
            ] {
                let at = origin(POINT { x, y }, area, scale, gap, position, content);
                assert_eq!((at.x, at.y), expected);
                for (x, y) in [(-1, 0), (-1920, 1079), (-1, 1079), (-1920, 0)] {
                    let at = origin(POINT { x, y }, area, scale, gap, position, content);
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
        for (content, w) in [
            (Content::Both, 68.),
            (Content::Icon, 43.),
            (Content::Text, 56.),
        ] {
            assert_eq!(motion(0, content).alpha, 0);
            assert_eq!(motion(95, content).check, 0.);
            assert_eq!(motion(HOLD, content).check, 1.);
            assert_eq!(motion(HOLD, content).body, Rect::new(9., 10., w, 24.));
            assert_eq!(motion(HOLD, content).alpha, 255);
            assert_eq!(motion(HOLD, content).body, motion(EXIT, content).body);
            let mut last = motion(0, content).body;
            for ms in 1..=LIFETIME {
                let b = motion(ms, content).body;
                assert!(b.x >= last.x && b.x + b.w >= last.x + last.w - 0.001);
                assert!((b.y + b.h / 2. - 22.).abs() < 0.001);
                last = b;
            }
            assert_eq!(motion(LIFETIME, content).alpha, 0);
        }
    }

    #[test]
    fn animation_fits_canvas_at_multiple_scales() {
        for scale in [0.75, 1., 1.25, 1.5, 2.] {
            for content in [Content::Icon, Content::Both, Content::Text] {
                for (dark, style) in [
                    (false, Style::Flat),
                    (true, Style::Flat),
                    (false, Style::Glossy),
                    (true, Style::Glossy),
                    (false, Style::Linear),
                    (true, Style::Vercel),
                    (false, Style::Discord),
                ] {
                    for ms in (0..LIFETIME).step_by(20) {
                        let pose = motion(ms, content);
                        let image = confirmation(scale, dark, style, content, ms, &pose).unwrap();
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

    #[test]
    fn timing_skips_static_frames() {
        assert_eq!(next_frame(1000, 0, 144, true), 6945);
        assert_eq!(next_frame(210000, 200, 120, true), 610000);
        assert_eq!(next_frame(1000, 0, 60, false), 780000);
    }

    #[test]
    fn visual_center_matches_the_drawn_ink() {
        let scale = 4.;
        let image = confirmation(
            scale,
            false,
            Style::Flat,
            Content::Both,
            HOLD,
            &motion(HOLD, Content::Both),
        )
        .unwrap();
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
            (center - visual_center(Content::Both)).abs() < 1.5,
            "{center}"
        );
    }
}

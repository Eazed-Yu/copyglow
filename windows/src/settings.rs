use crate::preferences::{Animation, Preferences, Theme};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::*},
    },
};

pub const CLASS: PCWSTR = w!("CopyGlow.Settings");
const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
pub const PREVIEW: i32 = 10;
pub const TOGGLE: i32 = 11;
pub const SYSTEM: i32 = 12;
const LIGHT: i32 = 13;
pub const DARK: i32 = 14;
pub const ANIM_SPRING: i32 = 15;
const ANIM_PULSE: i32 = 16;
const ANIM_LIFT: i32 = 17;
pub const ANIM_DUPE: i32 = 18;

const LABELS: [&str; 9] = [
    "预览提示",
    "启用复制提示",
    "自动",
    "浅色",
    "深色",
    "轻弹微勾",
    "光环脉冲",
    "折纸浮现",
    "双层叠影",
];

const ANIM_TAGS: [&str; 4] = ["Spring", "Pulse", "Lift", "Dupe"];
const ANIM_DESCS: [&str; 4] = [
    "弹性微缩与笔触绘制",
    "雷达光环扩散确认",
    "无重力上浮与淡出",
    "双层卡片剥离叠影",
];

// Client coordinates in DIPs.
const WIDTH: i32 = 424;
const HEIGHT: i32 = 376;
const CARD: [i32; 4] = [20, 62, 404, 178];
const TRACK: [i32; 4] = [226, 134, 390, 164];
const CONTROLS: [(i32, u32, [i32; 4]); 9] = [
    (PREVIEW, WS_GROUP | WS_TABSTOP, [326, 16, 404, 46]),
    (
        TOGGLE,
        WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        [22, 64, 402, 118],
    ),
    (
        SYSTEM,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [229, 137, 282, 161],
    ),
    (LIGHT, BS_AUTORADIOBUTTON as u32, [282, 137, 335, 161]),
    (DARK, BS_AUTORADIOBUTTON as u32, [335, 137, 387, 161]),
    (
        ANIM_SPRING,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [20, 212, 208, 272],
    ),
    (
        ANIM_PULSE,
        BS_AUTORADIOBUTTON as u32,
        [216, 212, 404, 272],
    ),
    (ANIM_LIFT, BS_AUTORADIOBUTTON as u32, [20, 280, 208, 340]),
    (
        ANIM_DUPE,
        BS_AUTORADIOBUTTON as u32,
        [216, 280, 404, 340],
    ),
];

#[derive(Clone, Copy)]
struct Scale(i32);

impl Scale {
    fn px(self, dip: i32) -> i32 {
        (dip * self.0 + 48) / 96
    }

    fn rect(self, coords: [i32; 4]) -> RECT {
        let [left, top, right, bottom] = coords.map(|v| self.px(v));
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    unsafe fn window_size(self) -> (i32, i32) {
        let mut bounds = self.rect([0, 0, WIDTH, HEIGHT]);
        AdjustWindowRectExForDpi(&mut bounds, STYLE, 0, 0, self.0 as u32);
        (bounds.right - bounds.left, bounds.bottom - bounds.top)
    }
}

pub unsafe fn create(proc: WNDPROC) -> HWND {
    let instance = GetModuleHandleW(null());
    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_WIN95_CLASSES,
    });
    let class = WNDCLASSW {
        hInstance: instance,
        lpszClassName: CLASS,
        lpfnWndProc: proc,
        hIcon: LoadIconW(instance, 1 as _),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    RegisterClassW(&class);
    let (width, height) = Scale(GetDpiForSystem() as i32).window_size();
    let mut work = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
    CreateWindowExW(
        0,
        CLASS,
        w!("CopyGlow 设置"),
        STYLE,
        work.left + (work.right - work.left - width).max(0) / 2,
        work.top + (work.bottom - work.top - height).max(0) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    )
}

pub unsafe fn init(hwnd: HWND, prefs: Preferences) {
    let instance = GetModuleHandleW(null());
    let scale = Scale(GetDpiForWindow(hwnd) as i32);
    for (id, style, bounds) in CONTROLS {
        let r = scale.rect(bounds);
        let checked = id == SYSTEM + prefs.theme as i32
            || id == ANIM_SPRING + prefs.animation as i32;
        let label = wide(LABELS[(id - PREVIEW) as usize]);
        let button = CreateWindowExW(
            0,
            w!("BUTTON"),
            label.as_ptr(),
            WS_CHILD | WS_VISIBLE | style | if checked { WS_TABSTOP } else { 0 },
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            hwnd,
            id as _,
            instance,
            null(),
        );
        if checked || (id == TOGGLE && prefs.enabled) {
            SendMessageW(button, BM_SETCHECK, BST_CHECKED as usize, 0);
        }
    }
    let tip = CreateWindowExW(
        WS_EX_TOPMOST,
        TOOLTIPS_CLASSW,
        null(),
        WS_POPUP | TTS_ALWAYSTIP,
        0,
        0,
        0,
        0,
        hwnd,
        null_mut(),
        instance,
        null(),
    );
    let tool = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
        hwnd,
        uId: GetDlgItem(hwnd, PREVIEW) as usize,
        lpszText: w!("预览当前动效 (Ctrl+Enter)").cast_mut(),
        ..Default::default()
    };
    SendMessageW(tip, TTM_ADDTOOLW, 0, &tool as *const _ as isize);
}

pub unsafe fn read(hwnd: HWND) -> Preferences {
    let checked = |id| SendDlgItemMessageW(hwnd, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    Preferences {
        enabled: checked(TOGGLE),
        theme: if checked(DARK) {
            Theme::Dark
        } else if checked(LIGHT) {
            Theme::Light
        } else {
            Theme::System
        },
        animation: if checked(ANIM_PULSE) {
            Animation::Pulse
        } else if checked(ANIM_LIFT) {
            Animation::Lift
        } else if checked(ANIM_DUPE) {
            Animation::Dupe
        } else {
            Animation::Spring
        },
    }
}

pub unsafe fn resize(hwnd: HWND, suggested: &RECT) {
    let scale = Scale(GetDpiForWindow(hwnd) as i32);
    let (width, height) = scale.window_size();
    SetWindowPos(
        hwnd,
        null_mut(),
        suggested.left,
        suggested.top,
        width,
        height,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
    for (id, _, bounds) in CONTROLS {
        let r = scale.rect(bounds);
        MoveWindow(
            GetDlgItem(hwnd, id),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            0,
        );
    }
    RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

pub unsafe fn refresh(hwnd: HWND, dark: bool) {
    let value = dark as i32;
    let arg = (&value as *const i32).cast();
    if DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, arg, 4) < 0 {
        DwmSetWindowAttribute(hwnd, 19, arg, 4); // Windows 10 before 20H1
    }
    RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

// Colors are 0xRRGGBB, matching DWM and 32-bit DIBs. GDI takes COLORREF.
fn swap_rb(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}

fn mix(a: u32, b: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let from = ((a >> shift) & 255) as f32;
        let to = ((b >> shift) & 255) as f32;
        ((from + (to - from) * amount).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    bg: u32,
    card: u32,
    card_hover: u32,
    card_active: u32,
    border: u32,
    divider: u32,
    track: u32,
    seg_active: u32,
    seg_border: u32,
    text: u32,
    muted: u32,
    subtle: u32,
    accent: u32,
    live: u32,
    pill_bg: u32,
    switch_off: u32,
}

impl Palette {
    pub unsafe fn system(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: 0x0e0f12,
                card: 0x15161b,
                card_hover: 0x1b1d24,
                card_active: 0x181c26,
                border: 0x24262e,
                divider: 0x1e2028,
                track: 0x101116,
                seg_active: 0x232630,
                seg_border: 0x343846,
                text: 0xf3f4f6,
                muted: 0x8a8f98,
                subtle: 0x5c616b,
                accent: 0x38bdf8,
                live: 0x34d399,
                pill_bg: 0x161922,
                switch_off: 0x272a34,
            }
        } else {
            Self {
                dark: false,
                bg: 0xf6f8fb,
                card: 0xffffff,
                card_hover: 0xf8fafc,
                card_active: 0xf0f7ff,
                border: 0xe3e8ef,
                divider: 0xedf1f6,
                track: 0xedf1f6,
                seg_active: 0xffffff,
                seg_border: 0xd4dce6,
                text: 0x0f172a,
                muted: 0x64748b,
                subtle: 0x94a3b8,
                accent: 0x0284c7,
                live: 0x10b981,
                pill_bg: 0xedf2f7,
                switch_off: 0xcbd5e1,
            }
        }
    }
}

pub unsafe fn paint(hwnd: HWND, c: Palette, enabled: bool, status: &str) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let s = Scale(GetDpiForWindow(hwnd) as i32);

    fill(dc, ps.rcPaint, c.bg);

    // Header: Title + Status Pill
    text(
        dc,
        s.rect([20, 16, 128, 46]),
        "CopyGlow",
        s.px(16),
        FW_BOLD,
        c.text,
        DT_LEFT,
    );
    let pill = s.rect([112, 21, 174, 41]);
    rounded_bordered(dc, pill, s.px(10), c.pill_bg, c.border, c.bg, s.px(1).max(1));
    let dot = s.rect([121, 28, 127, 34]);
    rounded(
        dc,
        dot,
        s.px(3),
        if enabled { c.live } else { c.subtle },
        c.pill_bg,
    );
    text(
        dc,
        s.rect([131, 21, 170, 41]),
        if enabled { "运行中" } else { "已暂停" },
        s.px(11),
        FW_MEDIUM,
        c.muted,
        DT_LEFT,
    );

    // General Card
    rounded_bordered(
        dc,
        s.rect(CARD),
        s.px(10),
        c.card,
        c.border,
        c.bg,
        s.px(1).max(1),
    );
    fill(dc, s.rect([21, 120, 403, 121]), c.divider);

    // Theme Row Labels
    text(
        dc,
        s.rect([34, 129, 210, 149]),
        "外观主题",
        s.px(13),
        FW_MEDIUM,
        c.text,
        DT_LEFT,
    );
    text(
        dc,
        s.rect([34, 149, 210, 167]),
        "设置面板与提示徽章配色",
        s.px(11),
        FW_NORMAL,
        c.muted,
        DT_LEFT,
    );
    rounded_bordered(
        dc,
        s.rect(TRACK),
        s.px(7),
        c.track,
        c.border,
        c.card,
        s.px(1).max(1),
    );

    // Motion Section Kicker
    text(
        dc,
        s.rect([22, 190, 320, 206]),
        "动效样式  ·  点击即时预览",
        s.px(11),
        FW_SEMIBOLD,
        c.muted,
        DT_LEFT,
    );

    // Footer Status
    text(
        dc,
        s.rect([22, 349, 404, 367]),
        status,
        s.px(11),
        FW_NORMAL,
        c.muted,
        DT_LEFT,
    );

    EndPaint(hwnd, &ps);
}

// Common Controls v6 draws real checkbox/radio buttons through this hook, so
// their checked states, keyboard behavior and accessible names stay native.
pub unsafe fn draw_control(hwnd: HWND, lp: LPARAM, c: Palette) -> LRESULT {
    let header = &*(lp as *const NMHDR);
    let id = header.idFrom as i32;
    if header.code != NM_CUSTOMDRAW || !(PREVIEW..=ANIM_DUPE).contains(&id) {
        return 0;
    }
    let draw = &*(lp as *const NMCUSTOMDRAW);
    if draw.dwDrawStage != CDDS_PREPAINT {
        return CDRF_DODEFAULT as isize;
    }
    let s = Scale(GetDpiForWindow(hwnd) as i32);
    let dc = draw.hdc;
    let r = draw.rc;
    let label = LABELS[(id - PREVIEW) as usize];
    let down = draw.uItemState & CDIS_SELECTED != 0;
    let hot = draw.uItemState & CDIS_HOT != 0;
    let checked = SendMessageW(header.hwndFrom, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let focus = GetFocus() == header.hwndFrom
        && SendMessageW(header.hwndFrom, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0;
    let bw = s.px(1).max(1);

    if id == TOGGLE {
        fill(dc, r, c.card);
        text(
            dc,
            s.rect([12, 9, 290, 29]),
            label,
            s.px(13),
            FW_MEDIUM,
            c.text,
            DT_LEFT,
        );
        text(
            dc,
            s.rect([12, 29, 290, 47]),
            "复制时在光标旁显示轻量化动效",
            s.px(11),
            FW_NORMAL,
            c.muted,
            DT_LEFT,
        );
        let rail = s.rect([330, 17, 368, 37]);
        let mut color = if checked { c.accent } else { c.switch_off };
        if hot || down {
            color = mix(color, c.text, 0.12);
        }
        if focus {
            rounded(dc, inset(rail, -s.px(3)), s.px(13), c.accent, c.card);
            rounded(dc, inset(rail, -s.px(1)), s.px(11), c.card, c.accent);
        }
        rounded(dc, rail, s.px(10), color, c.card);
        let mut thumb = inset(rail, s.px(2));
        let diameter = thumb.bottom - thumb.top;
        if checked {
            thumb.left = thumb.right - diameter;
        } else {
            thumb.right = thumb.left + diameter;
        }
        rounded(dc, thumb, diameter, 0xffffff, color);
    } else if id == PREVIEW {
        fill(dc, r, c.bg);
        let mut bg = c.card;
        let mut bd = c.border;
        if down || hot {
            bg = c.card_hover;
            bd = c.seg_border;
        }
        if focus {
            bd = c.accent;
        }
        rounded_bordered(dc, r, s.px(7), bg, bd, c.bg, bw);
        text(dc, r, label, s.px(12), FW_MEDIUM, c.text, DT_CENTER);
    } else if (SYSTEM..=DARK).contains(&id) {
        fill(dc, r, c.track);
        let bg = if checked {
            c.seg_active
        } else if hot || down {
            mix(c.track, c.text, 0.05)
        } else {
            c.track
        };
        let bd = if focus {
            c.accent
        } else if checked {
            c.seg_border
        } else {
            bg
        };
        rounded_bordered(dc, r, s.px(5), bg, bd, c.track, bw);
        text(
            dc,
            r,
            label,
            s.px(12),
            if checked { FW_SEMIBOLD } else { FW_NORMAL },
            if checked || hot { c.text } else { c.muted },
            DT_CENTER,
        );
    } else {
        // Motion preset card
        let idx = (id - ANIM_SPRING) as usize;
        fill(dc, r, c.bg);
        let bg = if checked {
            c.card_active
        } else if hot || down {
            c.card_hover
        } else {
            c.card
        };
        let bd = if checked || focus {
            c.accent
        } else if hot {
            c.seg_border
        } else {
            c.border
        };
        rounded_bordered(dc, r, s.px(9), bg, bd, c.bg, bw);

        text(
            dc,
            s.rect([12, 10, 120, 30]),
            label,
            s.px(13),
            FW_SEMIBOLD,
            c.text,
            DT_LEFT,
        );
        text(
            dc,
            s.rect([116, 11, 176, 29]),
            ANIM_TAGS[idx],
            s.px(10),
            FW_SEMIBOLD,
            if checked { c.accent } else { c.subtle },
            DT_RIGHT,
        );
        text(
            dc,
            s.rect([12, 33, 178, 51]),
            ANIM_DESCS[idx],
            s.px(11),
            FW_NORMAL,
            c.muted,
            DT_LEFT,
        );
    }
    CDRF_SKIPDEFAULT as isize
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe fn text(
    dc: HDC,
    mut r: RECT,
    label: &str,
    height: i32,
    weight: u32,
    color: u32,
    align: u32,
) {
    let face = if label.is_ascii() {
        w!("Segoe UI")
    } else {
        w!("Microsoft YaHei UI")
    };
    let font = CreateFontW(
        -height,
        0,
        0,
        0,
        weight as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        face,
    );
    let old = SelectObject(dc, font);
    let mode = SetBkMode(dc, TRANSPARENT as i32);
    let previous = SetTextColor(dc, swap_rb(color));
    DrawTextW(
        dc,
        wide(label).as_ptr(),
        -1,
        &mut r,
        DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | align,
    );
    SetTextColor(dc, previous);
    SetBkMode(dc, mode);
    SelectObject(dc, old);
    DeleteObject(font);
}

fn inset(r: RECT, by: i32) -> RECT {
    RECT {
        left: r.left + by,
        top: r.top + by,
        right: r.right - by,
        bottom: r.bottom - by,
    }
}

unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    let old = SetDCBrushColor(dc, swap_rb(color));
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
    SetDCBrushColor(dc, old);
}

unsafe fn rounded_bordered(
    dc: HDC,
    r: RECT,
    radius: i32,
    fill_color: u32,
    border_color: u32,
    outer_bg: u32,
    border_w: i32,
) {
    if border_color == fill_color {
        rounded(dc, r, radius, fill_color, outer_bg);
    } else {
        rounded(dc, r, radius, border_color, outer_bg);
        rounded(
            dc,
            inset(r, border_w),
            (radius - border_w).max(0),
            fill_color,
            border_color,
        );
    }
}

// Only the corners need fractional pixel coverage. Use a top-down DIB so the
// cards, track and switch remain smooth at fractional display scales.
unsafe fn rounded(dc: HDC, r: RECT, radius: i32, fg: u32, bg: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let radius = radius.min(w / 2).min(h / 2);
    if radius <= 0 || fg == bg {
        fill(dc, r, fg);
        return;
    }
    let mut pixels = vec![fg; (w * h) as usize];
    for y in 0..radius {
        for x in 0..radius {
            let dx = (radius - x) as f32 - 0.5;
            let dy = (radius - y) as f32 - 0.5;
            let coverage = (radius as f32 + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let color = mix(bg, fg, coverage);
            for row in [y, h - y - 1] {
                pixels[(row * w + x) as usize] = color;
                pixels[(row * w + w - x - 1) as usize] = color;
            }
        }
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    SetDIBitsToDevice(
        dc,
        r.left,
        r.top,
        w as u32,
        h as u32,
        0,
        0,
        0,
        h as u32,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}

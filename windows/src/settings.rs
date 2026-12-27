use crate::preferences::{Preferences, Theme};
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
const LABELS: [&str; 5] = ["预览", "在鼠标旁显示复制提示", "跟随系统", "浅色", "深色"];

// Client coordinates in DIPs. Shared edges are scaled before computing widths.
const WIDTH: i32 = 384;
const HEIGHT: i32 = 194;
const TRACK: [i32; 4] = [154, 136, 362, 172];
const CONTROLS: [(i32, u32, [i32; 4]); 5] = [
    (PREVIEW, WS_GROUP | WS_TABSTOP, [292, 16, 362, 48]),
    (
        TOGGLE,
        WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        [22, 62, 366, 112],
    ),
    (
        SYSTEM,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [157, 139, 241, 169],
    ),
    (LIGHT, BS_AUTORADIOBUTTON as u32, [241, 139, 300, 169]),
    (DARK, BS_AUTORADIOBUTTON as u32, [300, 139, 359, 169]),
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
        let checked = id == SYSTEM + prefs.theme as i32;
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
        lpszText: w!("预览 (Ctrl+Enter)").cast_mut(),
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
    surface: u32,
    text: u32,
    muted: u32,
    track: u32,
    selected: u32,
    accent: u32,
    tint: u32,
}

impl Palette {
    pub unsafe fn system(dark: bool) -> Self {
        let mut raw = 0;
        let mut opaque = 0;
        let color = if DwmGetColorizationColor(&mut raw, &mut opaque) >= 0 {
            raw & 0xffffff
        } else {
            swap_rb(GetSysColor(COLOR_HIGHLIGHT))
        };
        Self::from_accent(dark, color)
    }

    fn from_accent(dark: bool, color: u32) -> Self {
        let (surface, text, track, selected) = if dark {
            (0x1c1c20, 0xf5f5f7, 0x121215, 0x38383e)
        } else {
            (0xfcfcfd, 0x202127, 0xebecf0, 0xffffff)
        };
        // Keep very light accents readable on white and deep accents on charcoal.
        let brightness = (color >> 16) * 3 + ((color >> 8) & 255) * 6 + (color & 255);
        let weight = if (brightness < 1280) == dark {
            0.32
        } else {
            0.55
        };
        Self {
            dark,
            surface,
            text,
            track,
            selected,
            muted: mix(text, surface, 0.36),
            accent: mix(text, color, weight),
            tint: mix(surface, color, 0.15),
        }
    }
}

pub unsafe fn paint(hwnd: HWND, colors: Palette) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let s = Scale(GetDpiForWindow(hwnd) as i32);
    fill(dc, ps.rcPaint, colors.surface);
    text(
        dc,
        s.rect([22, 16, 200, 48]),
        "CopyGlow",
        s.px(19),
        FW_SEMIBOLD,
        colors.text,
        DT_LEFT,
    );
    fill(
        dc,
        s.rect([22, 122, 362, 123]),
        mix(colors.surface, colors.text, 0.11),
    );
    text(
        dc,
        s.rect([22, 136, 145, 172]),
        "外观",
        s.px(14),
        FW_NORMAL,
        colors.text,
        DT_LEFT,
    );
    rounded(dc, s.rect(TRACK), s.px(9), colors.track, colors.surface);
    EndPaint(hwnd, &ps);
}

// Common Controls v6 draws real checkbox/radio buttons through this hook, so
// their checked states, keyboard behavior and accessible names stay native.
pub unsafe fn draw_control(hwnd: HWND, lp: LPARAM, c: Palette, status: &str) -> LRESULT {
    let header = &*(lp as *const NMHDR);
    let id = header.idFrom as i32;
    if header.code != NM_CUSTOMDRAW || !(PREVIEW..=DARK).contains(&id) {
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
    let base = if id >= SYSTEM { c.track } else { c.surface };
    fill(dc, r, base);
    if id == TOGGLE {
        text(
            dc,
            s.rect([0, 2, 284, 25]),
            label,
            s.px(14),
            FW_NORMAL,
            c.text,
            DT_LEFT,
        );
        text(
            dc,
            s.rect([0, 25, 284, 47]),
            status,
            s.px(12),
            FW_NORMAL,
            c.muted,
            DT_LEFT,
        );
        let rail = s.rect([302, 15, 340, 35]);
        let mut color = if checked {
            c.accent
        } else {
            mix(c.surface, c.text, 0.33)
        };
        if hot || down {
            color = mix(color, c.text, 0.15);
        }
        if focus {
            rounded(dc, inset(rail, -s.px(4)), s.px(14), c.accent, base);
            rounded(dc, inset(rail, -s.px(2)), s.px(12), c.surface, c.accent);
        }
        rounded(dc, rail, s.px(10), color, base);
        let mut thumb = inset(rail, s.px(3));
        let diameter = thumb.bottom - thumb.top;
        if checked {
            thumb.left = thumb.right - diameter;
        } else {
            thumb.right = thumb.left + diameter;
        }
        rounded(
            dc,
            thumb,
            diameter,
            if checked { c.surface } else { 0xffffff },
            color,
        );
    } else {
        let active = id == PREVIEW || checked;
        let mut bg = if id == PREVIEW {
            c.tint
        } else if checked {
            c.selected
        } else {
            c.track
        };
        if down || hot {
            bg = mix(bg, c.accent, if down { 0.20 } else { 0.09 });
        }
        let radius = s.px(6);
        if focus {
            rounded(dc, r, radius, c.accent, base);
            rounded(dc, inset(r, s.px(2)), radius - s.px(2), bg, c.accent);
        } else {
            rounded(dc, r, radius, bg, base);
        }
        text(
            dc,
            r,
            label,
            s.px(13),
            if active { FW_SEMIBOLD } else { FW_NORMAL },
            if id == PREVIEW && !hot && !down {
                c.accent
            } else if active {
                c.text
            } else {
                c.muted
            },
            DT_CENTER,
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

// Only the corners need fractional pixel coverage. Use a top-down DIB so the
// track and switch remain smooth at fractional display scales.
unsafe fn rounded(dc: HDC, r: RECT, radius: i32, fg: u32, bg: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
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

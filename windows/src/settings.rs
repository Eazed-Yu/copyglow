use crate::preferences::{Preferences, Theme};
use cpui_render::{Color, Font, FontWeight, Frame, Rect, Stroke};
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
pub const AUTOSTART: i32 = 12;
pub const SYSTEM: i32 = 13;
const LIGHT: i32 = 14;
pub const DARK: i32 = 15;

const LABELS: [&str; 6] = [
    "预览提示",
    "启用复制提示",
    "开机自动启动",
    "自动",
    "浅色",
    "深色",
];

// Client coordinates in DIPs.
const WIDTH: i32 = 424;
const HEIGHT: i32 = 326;
const HERO: [i32; 4] = [20, 18, 404, 102];
const CARD: [i32; 4] = [20, 114, 404, 288];
const TRACK: [i32; 4] = [226, 244, 390, 274];
const CONTROLS: [(i32, u32, [i32; 4]); 6] = [
    (PREVIEW, WS_GROUP | WS_TABSTOP, [310, 45, 388, 75]),
    (
        TOGGLE,
        WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        [22, 116, 402, 170],
    ),
    (
        AUTOSTART,
        WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        [22, 174, 402, 228],
    ),
    (
        SYSTEM,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [229, 247, 282, 271],
    ),
    (LIGHT, BS_AUTORADIOBUTTON as u32, [282, 247, 335, 271]),
    (DARK, BS_AUTORADIOBUTTON as u32, [335, 247, 387, 271]),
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

pub unsafe fn init(hwnd: HWND, prefs: Preferences, autostart: bool) {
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
        if checked || (id == TOGGLE && prefs.enabled) || (id == AUTOSTART && autostart) {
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
        lpszText: w!("预览提示 (Ctrl+Enter)").cast_mut(),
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

pub unsafe fn set_checked(hwnd: HWND, id: i32, checked: bool) {
    SendDlgItemMessageW(
        hwnd,
        id,
        BM_SETCHECK,
        if checked { BST_CHECKED } else { BST_UNCHECKED } as usize,
        0,
    );
}

pub unsafe fn is_checked(hwnd: HWND, id: i32) -> bool {
    SendDlgItemMessageW(hwnd, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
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
        DwmSetWindowAttribute(hwnd, 19, arg, 4);
    }
    RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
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
    hero: u32,
    hero_edge: u32,
    capsule: u32,
    capsule_edge: u32,
    ink: u32,
    check: u32,
}

impl Palette {
    pub unsafe fn system(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: 0x0f1411,
                card: 0x161d19,
                card_hover: 0x1d2621,
                border: 0x26312b,
                divider: 0x1f2923,
                track: 0x111814,
                seg_active: 0x26342d,
                seg_border: 0x3a4d43,
                text: 0xedf4ee,
                muted: 0x8fa197,
                subtle: 0x5f7067,
                accent: 0x5e9f80,
                live: 0x7fcb9f,
                pill_bg: 0x1a2420,
                switch_off: 0x2d3932,
                hero: 0x1e3028,
                hero_edge: 0x2e4238,
                capsule: 0x283a32,
                capsule_edge: 0x4a5f54,
                ink: 0xeff5f0,
                check: 0xa9d8bc,
            }
        } else {
            Self {
                dark: false,
                bg: 0xf4f8f3,
                card: 0xffffff,
                card_hover: 0xf3f8f2,
                border: 0xdbe6db,
                divider: 0xe8f0e8,
                track: 0xeaf2ea,
                seg_active: 0xffffff,
                seg_border: 0xc5d8c8,
                text: 0x22352d,
                muted: 0x566b60,
                subtle: 0x9db0a4,
                accent: 0x4f8a70,
                live: 0x5fae84,
                pill_bg: 0xf3f9f0,
                switch_off: 0xc3d2c7,
                hero: 0xdcede0,
                hero_edge: 0xc6ddcf,
                capsule: 0xedf7ee,
                capsule_edge: 0xb9d3c3,
                ink: 0x36493f,
                check: 0x4a8468,
            }
        }
    }
}

fn rect([x, y, right, bottom]: [i32; 4]) -> Rect {
    Rect::new(x as f32, y as f32, (right - x) as f32, (bottom - y) as f32)
}

fn label(frame: &mut Frame<'_>, bounds: Rect, value: &str, font: Font, color: u32, center: bool) {
    let metrics = frame.metrics(font);
    let baseline = bounds.y + (bounds.h + metrics.ascent - metrics.descent) / 2.;
    let x = if center {
        bounds.x + (bounds.w - frame.measure(font, value)) / 2.
    } else {
        bounds.x
    };
    frame.text(font, (x, baseline), value, Color::hex(color), bounds);
}

fn panel(frame: &mut Frame<'_>, r: Rect, radius: f32, fill: u32, edge: u32) {
    frame.rounded(r, radius, Color::hex(edge));
    frame.rounded(
        Rect::new(r.x + 1., r.y + 1., r.w - 2., r.h - 2.),
        radius - 1.,
        Color::hex(fill),
    );
}

unsafe fn present(dc: HDC, r: RECT, dpi: u32, paint: impl FnMut(&mut Frame<'_>)) -> bool {
    let Some(image) = crate::ui::draw(r.right - r.left, r.bottom - r.top, dpi as f32 / 96., paint)
    else {
        return false;
    };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: image.width as i32,
            biHeight: -(image.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    SetDIBitsToDevice(
        dc,
        r.left,
        r.top,
        image.width,
        image.height,
        0,
        0,
        0,
        image.height,
        image.pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    ) != 0
}

fn draw_settings(frame: &mut Frame<'_>, c: Palette, enabled: bool, status: &str) {
    let normal = Font::ui(11.);
    let medium = Font::ui(13.).weight(FontWeight::MEDIUM);
    frame.rect(frame.bounds(), Color::hex(c.bg));
    panel(frame, rect(HERO), 12., c.hero, c.hero_edge);
    label(
        frame,
        rect([36, 28, 126, 54]),
        "CopyGlow",
        Font::ui(17.).bold(),
        c.text,
        false,
    );
    frame.rounded(rect([126, 31, 188, 51]), 10., Color::hex(c.pill_bg));
    frame.rounded(
        rect([135, 38, 141, 44]),
        3.,
        Color::hex(if enabled { c.live } else { c.subtle }),
    );
    label(
        frame,
        rect([145, 31, 186, 51]),
        if enabled { "运行中" } else { "已暂停" },
        normal,
        c.muted,
        false,
    );
    // A still of the feedback capsule.
    let sample = rect([36, 64, 104, 88]);
    panel(frame, sample, 12., c.capsule, c.capsule_edge);
    let font = Font::ui(11.5);
    let x = 70. - (frame.measure(font, "已复制") + 12.) / 2.;
    label(
        frame,
        Rect::new(x, 64., 104. - x, 24.),
        "已复制",
        font,
        c.ink,
        false,
    );
    let x = x + frame.measure(font, "已复制") + 4.5;
    frame.stroke(
        &[
            Stroke::Line(x, 76., x + 2.5, 78.5),
            Stroke::Line(x + 2.5, 78.5, x + 7.5, 73.),
        ],
        1.45,
        Color::hex(c.check),
        sample,
    );
    panel(frame, rect(CARD), 12., c.card, c.border);
    frame.rect(rect([34, 172, 390, 173]), Color::hex(c.divider));
    frame.rect(rect([34, 230, 390, 231]), Color::hex(c.divider));
    label(
        frame,
        rect([34, 239, 210, 259]),
        "外观主题",
        medium,
        c.text,
        false,
    );
    label(
        frame,
        rect([34, 259, 210, 277]),
        "设置面板与提示配色",
        normal,
        c.muted,
        false,
    );
    panel(frame, rect(TRACK), 8., c.track, c.border);
    label(
        frame,
        rect([22, 298, 404, 316]),
        status,
        normal,
        c.muted,
        false,
    );
}

pub unsafe fn paint(hwnd: HWND, c: Palette, enabled: bool, status: &str) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    present(dc, client, GetDpiForWindow(hwnd), |frame| {
        draw_settings(frame, c, enabled, status)
    });
    EndPaint(hwnd, &ps);
}

pub unsafe fn draw_control(hwnd: HWND, lp: LPARAM, c: Palette) -> LRESULT {
    let header = &*(lp as *const NMHDR);
    let id = header.idFrom as i32;
    if header.code != NM_CUSTOMDRAW || !(PREVIEW..=DARK).contains(&id) {
        return 0;
    }
    let draw = &*(lp as *const NMCUSTOMDRAW);
    if draw.dwDrawStage != CDDS_PREPAINT {
        return CDRF_DODEFAULT as isize;
    }
    let title = LABELS[(id - PREVIEW) as usize];
    let down = draw.uItemState & CDIS_SELECTED != 0;
    let hot = draw.uItemState & CDIS_HOT != 0;
    let checked = SendMessageW(header.hwndFrom, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let focus = GetFocus() == header.hwndFrom
        && SendMessageW(header.hwndFrom, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0;
    let painted = present(draw.hdc, draw.rc, GetDpiForWindow(hwnd), |frame| {
        let bounds = frame.bounds();
        let medium = Font::ui(12.).weight(FontWeight::MEDIUM);
        if id == TOGGLE || id == AUTOSTART {
            let subtitle = if id == TOGGLE {
                "在鼠标旁显示「已复制 ✓」"
            } else {
                "登录 Windows 时在托盘静默运行"
            };
            frame.rect(bounds, Color::hex(c.card));
            if id == TOGGLE {
                // The first row overlaps the card's rounded top corners.
                frame.rect(bounds, Color::hex(c.bg));
                let card = Rect::new(-2., -2., 384., 174.);
                panel(frame, card, 12., c.card, c.border);
            }
            label(
                frame,
                rect([12, 9, 290, 29]),
                title,
                Font::ui(13.).weight(FontWeight::MEDIUM),
                c.text,
                false,
            );
            label(
                frame,
                rect([12, 29, 290, 47]),
                subtitle,
                Font::ui(11.),
                c.muted,
                false,
            );
            let mut color = if checked { c.accent } else { c.switch_off };
            if hot || down {
                color = mix(color, c.text, 0.12);
            }
            if focus {
                frame.rounded(rect([327, 14, 371, 40]), 13., Color::hex(c.accent));
                frame.rounded(rect([329, 16, 369, 38]), 11., Color::hex(c.card));
            }
            frame.rounded(rect([330, 17, 368, 37]), 10., Color::hex(color));
            frame.rounded(
                Rect::new(if checked { 350. } else { 332. }, 19., 16., 16.),
                8.,
                Color::hex(0xffffff),
            );
        } else if id == PREVIEW {
            frame.rect(bounds, Color::hex(c.hero));
            let bg = if down {
                c.track
            } else if hot {
                c.card_hover
            } else {
                c.card
            };
            let edge = if focus || down || hot {
                c.accent
            } else {
                c.seg_border
            };
            panel(frame, bounds, 8., bg, edge);
            if focus {
                let inner = Rect::new(1., 1., bounds.w - 2., bounds.h - 2.);
                panel(frame, inner, 7., bg, edge);
            }
            label(frame, bounds, title, medium, c.text, true);
        } else {
            frame.rect(bounds, Color::hex(c.track));
            let bg = if checked {
                c.seg_active
            } else if hot || down {
                mix(c.track, c.text, 0.05)
            } else {
                c.track
            };
            let edge = if focus {
                c.accent
            } else if checked {
                c.seg_border
            } else {
                bg
            };
            panel(frame, bounds, 5., bg, edge);
            let font = if checked {
                Font::ui(12.).weight(FontWeight::SEMIBOLD)
            } else {
                Font::ui(12.)
            };
            label(
                frame,
                bounds,
                title,
                font,
                if checked || hot { c.text } else { c.muted },
                true,
            );
        }
    });
    if painted {
        CDRF_SKIPDEFAULT as isize
    } else {
        CDRF_DODEFAULT as isize
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

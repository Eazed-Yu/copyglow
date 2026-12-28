use crate::preferences::{Content, Position, Preferences, Style, Theme};
use cpui_render::{Color, Font, FontWeight, Frame, Rect};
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
const DARK: i32 = 15;
const RIGHT: i32 = 16;
const LEFT: i32 = 17;
const ABOVE: i32 = 18;
const BELOW: i32 = 19;
const FLAT: i32 = 20;
const GLOSSY: i32 = 21;
const LINEAR: i32 = 22;
const VERCEL: i32 = 23;
const DISCORD: i32 = 24;
const BOTH: i32 = 25;
const ICON_ONLY: i32 = 26;
const TEXT_ONLY: i32 = 27;
const SMALLER: i32 = 28;
const LARGER: i32 = 29;
const FADE: i32 = 30;
pub const OPAQUE: i32 = 31;

const LABELS: [&str; 22] = [
    "预览提示",
    "启用复制提示",
    "开机自动启动",
    "自动",
    "浅色",
    "深色",
    "右侧",
    "左侧",
    "上方",
    "下方",
    "简约",
    "拟物",
    "Linear",
    "Vercel",
    "Discord",
    "图文",
    "仅图标",
    "仅文字",
    "减小提示",
    "放大提示",
    "降低不透明度",
    "提高不透明度",
];

// Client coordinates in DIPs.
const WIDTH: i32 = 424;
const HEIGHT: i32 = 558;
const CARD: [i32; 4] = [20, 114, 404, 520];
const TRACK: [i32; 4] = [226, 244, 390, 274];
const CONTROLS: [(i32, u32, [i32; 4]); 22] = [
    (PREVIEW, WS_GROUP | WS_TABSTOP, [326, 43, 404, 73]),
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
    (
        RIGHT,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [195, 305, 243, 329],
    ),
    (LEFT, BS_AUTORADIOBUTTON as u32, [243, 305, 291, 329]),
    (ABOVE, BS_AUTORADIOBUTTON as u32, [291, 305, 339, 329]),
    (BELOW, BS_AUTORADIOBUTTON as u32, [339, 305, 387, 329]),
    (
        FLAT,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [108, 363, 154, 387],
    ),
    (GLOSSY, BS_AUTORADIOBUTTON as u32, [154, 363, 200, 387]),
    (LINEAR, BS_AUTORADIOBUTTON as u32, [200, 363, 258, 387]),
    (VERCEL, BS_AUTORADIOBUTTON as u32, [258, 363, 316, 387]),
    (DISCORD, BS_AUTORADIOBUTTON as u32, [316, 363, 387, 387]),
    (
        BOTH,
        WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [207, 421, 261, 445],
    ),
    (ICON_ONLY, BS_AUTORADIOBUTTON as u32, [261, 421, 324, 445]),
    (TEXT_ONLY, BS_AUTORADIOBUTTON as u32, [324, 421, 387, 445]),
    (SMALLER, WS_GROUP | WS_TABSTOP, [118, 479, 142, 503]),
    (LARGER, WS_TABSTOP, [184, 479, 208, 503]),
    (FADE, WS_GROUP | WS_TABSTOP, [297, 479, 321, 503]),
    (OPAQUE, WS_TABSTOP, [363, 479, 387, 503]),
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
        let checked = id == SYSTEM + prefs.theme as i32
            || id == RIGHT + prefs.position as i32
            || id == FLAT + prefs.style as i32
            || id
                == match prefs.content {
                    Content::Both => BOTH,
                    Content::Icon => ICON_ONLY,
                    Content::Text => TEXT_ONLY,
                };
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

pub unsafe fn read(hwnd: HWND, previous: Preferences, id: i32) -> Preferences {
    let checked = |id| SendDlgItemMessageW(hwnd, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    Preferences {
        enabled: checked(TOGGLE),
        content: if checked(TEXT_ONLY) {
            Content::Text
        } else if checked(ICON_ONLY) {
            Content::Icon
        } else {
            Content::Both
        },
        size: match id {
            SMALLER => (previous.size - 5).max(75),
            LARGER => (previous.size + 5).min(200),
            _ => previous.size,
        },
        opacity: match id {
            FADE => (previous.opacity - 5).max(50),
            OPAQUE => (previous.opacity + 5).min(100),
            _ => previous.opacity,
        },
        style: if checked(DISCORD) {
            Style::Discord
        } else if checked(VERCEL) {
            Style::Vercel
        } else if checked(LINEAR) {
            Style::Linear
        } else if checked(GLOSSY) {
            Style::Glossy
        } else {
            Style::Flat
        },
        position: if checked(LEFT) {
            Position::Left
        } else if checked(ABOVE) {
            Position::Above
        } else if checked(BELOW) {
            Position::Below
        } else {
            Position::Right
        },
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

/// Monochrome surfaces with hairline borders. Green only ever means "live" or "copied".
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    bg: u32,
    card: u32,
    border: u32,
    divider: u32,
    track: u32,
    seg_active: u32,
    seg_border: u32,
    text: u32,
    muted: u32,
    subtle: u32,
    accent: u32,
    accent_hover: u32,
    on_accent: u32,
    focus: u32,
    live: u32,
    switch_off: u32,
    switch_hover: u32,
    knob_off: u32,
}

impl Palette {
    pub unsafe fn system(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: 0x000000,
                card: 0x0a0a0a,
                border: 0x333333,
                divider: 0x242424,
                track: 0x000000,
                seg_active: 0x262626,
                seg_border: 0x444444,
                text: 0xededed,
                muted: 0xa1a1a1,
                subtle: 0x666666,
                accent: 0xffffff,
                accent_hover: 0xcccccc,
                on_accent: 0x000000,
                focus: 0x0070f3,
                live: 0x00dc82,
                switch_off: 0x333333,
                switch_hover: 0x444444,
                knob_off: 0xa1a1a1,
            }
        } else {
            Self {
                dark: false,
                bg: 0xfafafa,
                card: 0xffffff,
                border: 0xeaeaea,
                divider: 0xeaeaea,
                track: 0xfafafa,
                seg_active: 0xffffff,
                seg_border: 0xd4d4d4,
                text: 0x171717,
                muted: 0x666666,
                subtle: 0xa1a1a1,
                accent: 0x171717,
                accent_hover: 0x383838,
                on_accent: 0xffffff,
                focus: 0x0070f3,
                live: 0x008a4e,
                switch_off: 0xc9c9c9,
                switch_hover: 0xb3b3b3,
                knob_off: 0xffffff,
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

fn draw_settings(
    frame: &mut Frame<'_>,
    c: Palette,
    prefs: Preferences,
    enabled: bool,
    status: &str,
) {
    let normal = Font::ui(11.);
    let medium = Font::ui(13.).weight(FontWeight::MEDIUM);
    frame.rect(frame.bounds(), Color::hex(c.bg));
    label(
        frame,
        rect([20, 28, 110, 54]),
        "CopyGlow",
        Font::ui(17.).weight(FontWeight::SEMIBOLD),
        c.text,
        false,
    );
    panel(frame, rect([108, 31, 172, 51]), 10., c.card, c.border);
    frame.rounded(
        rect([118, 38, 124, 44]),
        3.,
        Color::hex(if enabled { c.live } else { c.subtle }),
    );
    label(
        frame,
        rect([129, 31, 170, 51]),
        if enabled { "运行中" } else { "已暂停" },
        normal,
        c.muted,
        false,
    );
    // A still of the feedback capsule, in the selected style.
    frame.with_fade(Color::hex(c.bg), prefs.opacity as f32 / 100., |frame| {
        crate::feedback::sample(frame, c.dark, prefs);
    });
    panel(frame, rect(CARD), 8., c.card, c.border);
    frame.rect(rect([34, 172, 390, 173]), Color::hex(c.divider));
    frame.rect(rect([34, 230, 390, 231]), Color::hex(c.divider));
    frame.rect(rect([34, 288, 390, 289]), Color::hex(c.divider));
    frame.rect(rect([34, 346, 390, 347]), Color::hex(c.divider));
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
    panel(frame, rect(TRACK), 6., c.track, c.border);
    label(
        frame,
        rect([34, 297, 184, 317]),
        "提示位置",
        medium,
        c.text,
        false,
    );
    label(
        frame,
        rect([34, 317, 184, 335]),
        "相对于鼠标指针",
        normal,
        c.muted,
        false,
    );
    panel(frame, rect([192, 302, 390, 332]), 6., c.track, c.border);
    label(
        frame,
        rect([34, 360, 104, 390]),
        "提示样式",
        medium,
        c.text,
        false,
    );
    panel(frame, rect([105, 360, 390, 390]), 6., c.track, c.border);
    for y in [404, 462] {
        frame.rect(rect([34, y, 390, y + 1]), Color::hex(c.divider));
    }
    label(
        frame,
        rect([34, 413, 210, 433]),
        "提示内容",
        medium,
        c.text,
        false,
    );
    label(
        frame,
        rect([34, 433, 210, 451]),
        "选择胶囊内显示的内容",
        normal,
        c.muted,
        false,
    );
    panel(frame, rect([204, 418, 390, 448]), 6., c.track, c.border);
    for (left, x, title, value) in [
        (34, 115, "提示大小", prefs.size),
        (226, 294, "不透明度", prefs.opacity),
    ] {
        label(
            frame,
            rect([left, 476, x, 506]),
            title,
            medium,
            c.text,
            false,
        );
        panel(frame, rect([x, 476, x + 96, 506]), 6., c.track, c.border);
        label(
            frame,
            rect([x + 27, 479, x + 69, 503]),
            &format!("{value}%"),
            Font::ui(12.),
            c.text,
            true,
        );
    }
    label(
        frame,
        rect([20, 530, 404, 548]),
        status,
        normal,
        c.muted,
        false,
    );
}

pub unsafe fn paint(hwnd: HWND, c: Palette, prefs: Preferences, enabled: bool, status: &str) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    present(dc, client, GetDpiForWindow(hwnd), |frame| {
        draw_settings(frame, c, prefs, enabled, status)
    });
    EndPaint(hwnd, &ps);
}

pub unsafe fn draw_control(hwnd: HWND, lp: LPARAM, c: Palette) -> LRESULT {
    let header = &*(lp as *const NMHDR);
    let id = header.idFrom as i32;
    if header.code != NM_CUSTOMDRAW || !(PREVIEW..=OPAQUE).contains(&id) {
        return 0;
    }
    let draw = &*(lp as *const NMCUSTOMDRAW);
    if draw.dwDrawStage != CDDS_PREPAINT {
        return CDRF_DODEFAULT as isize;
    }
    let title = match id {
        SMALLER | FADE => "−",
        LARGER | OPAQUE => "+",
        _ => LABELS[(id - PREVIEW) as usize],
    };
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
                "在鼠标旁显示复制成功提示"
            } else {
                "登录 Windows 时在托盘静默运行"
            };
            frame.rect(bounds, Color::hex(c.card));
            if id == TOGGLE {
                // The first row overlaps the card's rounded top corners.
                frame.rect(bounds, Color::hex(c.bg));
                let card = Rect::new(-2., -2., 384., 406.);
                panel(frame, card, 8., c.card, c.border);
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
            let color = match (checked, hot || down) {
                (true, false) => c.accent,
                (true, true) => c.accent_hover,
                (false, false) => c.switch_off,
                (false, true) => c.switch_hover,
            };
            if focus {
                frame.rounded(rect([327, 14, 371, 40]), 13., Color::hex(c.focus));
                frame.rounded(rect([329, 16, 369, 38]), 11., Color::hex(c.card));
            }
            frame.rounded(rect([330, 17, 368, 37]), 10., Color::hex(color));
            frame.rounded(
                Rect::new(if checked { 350. } else { 332. }, 19., 16., 16.),
                8.,
                Color::hex(if checked { c.on_accent } else { c.knob_off }),
            );
        } else if id == PREVIEW {
            frame.rect(bounds, Color::hex(c.bg));
            let fill = if down || hot {
                c.accent_hover
            } else {
                c.accent
            };
            if focus {
                // A gap keeps the ring legible against the solid button.
                panel(frame, bounds, 6., c.bg, c.focus);
                let inner = Rect::new(3., 3., bounds.w - 6., bounds.h - 6.);
                frame.rounded(inner, 4., Color::hex(fill));
            } else {
                frame.rounded(bounds, 6., Color::hex(fill));
            }
            label(frame, bounds, title, medium, c.on_accent, true);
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
                c.focus
            } else if checked {
                c.seg_border
            } else {
                bg
            };
            panel(frame, bounds, 4., bg, edge);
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
                if checked || hot || id >= SMALLER {
                    c.text
                } else {
                    c.muted
                },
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

#![windows_subsystem = "windows"]

mod feedback;
mod preferences;
mod settings;

use feedback::Feedback;
use preferences::{Preferences, Store};
use settings::Palette;
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{
            DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener},
            LibraryLoader::GetModuleHandleW,
            Threading::*,
        },
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const TRAY_MESSAGE: u32 = WM_APP + 1;
const OPEN: i32 = 1;
const QUIT: i32 = 2;

struct App {
    store: Store,
    prefs: Cell<Preferences>,
    palette: Cell<Palette>,
    feedback: Feedback,
    listening: Cell<bool>,
    save_failed: Cell<bool>,
    tray_visible: Cell<bool>,
    taskbar_created: u32,
}

impl App {
    unsafe fn update_listener(&self, hwnd: HWND) {
        if self.prefs.get().enabled {
            if !self.listening.get() {
                self.listening.set(AddClipboardFormatListener(hwnd) != 0);
            }
        } else {
            if self.listening.replace(false) {
                RemoveClipboardFormatListener(hwnd);
            }
            self.feedback.dismiss();
        }
    }

    fn status(&self) -> &'static str {
        if self.save_failed.get() {
            "无法保存设置，当前更改仅本次有效"
        } else if !self.prefs.get().enabled {
            "复制提示已暂停"
        } else if !self.listening.get() {
            "无法监听剪贴板变化，请重新开启提示"
        } else {
            "仅监听剪贴板变化，不读取内容"
        }
    }

    unsafe fn refresh(&self, hwnd: HWND) {
        let palette = Palette::system(self.prefs.get().dark());
        self.palette.set(palette);
        settings::refresh(hwnd, palette.dark);
    }

    fn preview(&self) {
        self.feedback
            .show(self.palette.get().dark, self.prefs.get().animation);
    }
}

fn main() {
    unsafe {
        // An auto-reset event also catches relaunches during window creation.
        let reopen = CreateEventW(null(), 0, 0, w!("Local\\com.eazedyu.copyglow.showSettings"));
        if reopen.is_null() {
            MessageBoxW(
                null_mut(),
                w!("无法初始化 CopyGlow"),
                w!("CopyGlow"),
                MB_ICONERROR,
            );
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let existing = FindWindowW(settings::CLASS, null());
            let mut pid = 0;
            if !existing.is_null() && GetWindowThreadProcessId(existing, &mut pid) != 0 {
                AllowSetForegroundWindow(pid);
            }
            SetEvent(reopen);
        } else {
            run(reopen);
        }
        CloseHandle(reopen);
    }
}

unsafe fn run(reopen: HANDLE) {
    let hwnd = settings::create(Some(window_proc));
    if hwnd.is_null() {
        MessageBoxW(
            null_mut(),
            w!("无法打开设置窗口"),
            w!("CopyGlow"),
            MB_ICONERROR,
        );
        return;
    }
    let store = Store::detect();
    let prefs = store.load();
    let app = App {
        store,
        prefs: Cell::new(prefs),
        palette: Cell::new(Palette::system(prefs.dark())),
        feedback: Feedback::new(),
        listening: Cell::new(false),
        save_failed: Cell::new(false),
        tray_visible: Cell::new(false),
        taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
    };
    // The HWND is destroyed before this stack frame returns. Nested messages share
    // the app by reference, including while the notification menu is tracking.
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, &app as *const App as isize);
    settings::init(hwnd, prefs);
    app.update_listener(hwnd);
    settings::refresh(hwnd, app.palette.get().dark);
    app.tray_visible.set(add_tray(hwnd));
    present(hwnd);

    let mut msg = MSG::default();
    'pump: loop {
        match MsgWaitForMultipleObjectsEx(1, &reopen, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) {
            WAIT_OBJECT_0 => present(hwnd),
            WAIT_FAILED => break,
            _ => {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        break 'pump;
                    }
                    if msg.message == WM_KEYDOWN
                        && msg.wParam == VK_RETURN as usize
                        && GetKeyState(VK_CONTROL as i32) < 0
                    {
                        app.preview();
                    } else if IsDialogMessageW(hwnd, &msg) == 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
    }
    if IsWindow(hwnd) != 0 {
        DestroyWindow(hwnd);
    }
}

unsafe fn present(hwnd: HWND) {
    ShowWindow(
        hwnd,
        if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(hwnd);
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(app) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const App).as_ref() else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    match msg {
        WM_CLIPBOARDUPDATE if app.listening.get() => app.preview(),
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            app.refresh(hwnd);
        }
        WM_DPICHANGED => settings::resize(hwnd, &*(lp as *const RECT)),
        WM_PAINT => settings::paint(
            hwnd,
            app.palette.get(),
            app.prefs.get().enabled && app.listening.get(),
            app.status(),
        ),
        WM_SETCURSOR if wp as HWND != hwnd && lp as u16 as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_NOTIFY => return settings::draw_control(hwnd, lp, app.palette.get()),
        WM_COMMAND if wp >> 16 == BN_CLICKED as usize => match wp as u16 as i32 {
            IDCANCEL => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            settings::PREVIEW | IDOK => app.preview(),
            id @ (settings::TOGGLE
            | settings::SYSTEM..=settings::DARK
            | settings::ANIM_SPRING..=settings::ANIM_DUPE) => {
                let prefs = settings::read(hwnd);
                app.prefs.set(prefs);
                app.update_listener(hwnd);
                app.save_failed.set(!app.store.save(prefs));
                app.refresh(hwnd);
                if (settings::ANIM_SPRING..=settings::ANIM_DUPE).contains(&id) {
                    app.preview();
                }
            }
            _ => {}
        },
        TRAY_MESSAGE => match lp as u16 as u32 {
            NIN_SELECT | NIN_KEYSELECT => present(hwnd),
            WM_CONTEXTMENU => tray_menu(hwnd, wp),
            _ => {}
        },
        m if m == app.taskbar_created && m != 0 => app.tray_visible.set(add_tray(hwnd)),
        WM_CLOSE if app.tray_visible.get() => {
            ShowWindow(hwnd, SW_HIDE);
        }
        WM_DESTROY => {
            if app.listening.replace(false) {
                RemoveClipboardFormatListener(hwnd);
            }
            Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

// Shell defines NIN_KEYSELECT as NIN_SELECT | NINF_KEY.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

unsafe fn add_tray(hwnd: HWND) -> bool {
    let mut data = tray_data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = TRAY_MESSAGE;
    data.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as _);
    for (dst, ch) in data.szTip.iter_mut().zip("CopyGlow".encode_utf16()) {
        *dst = ch;
    }
    if Shell_NotifyIconW(NIM_ADD, &data) == 0 && Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
        return false;
    }
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, &data);
    true
}

unsafe fn tray_menu(hwnd: HWND, point: WPARAM) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    AppendMenuW(menu, MF_STRING, OPEN as usize, w!("打开设置"));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, QUIT as usize, w!("退出 CopyGlow"));
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
        point as i16 as i32,
        (point >> 16) as i16 as i32,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    match choice {
        OPEN => present(hwnd),
        QUIT => {
            DestroyWindow(hwnd);
        }
        _ => {
            Shell_NotifyIconW(NIM_SETFOCUS, &tray_data(hwnd));
        }
    }
}

//! Deermuda-Client-Launcher GUI: one small fixed-size raw Win32 window. Contains no launcher logic: every button runs
//! a function of the `deermuda_launcher` library on a worker thread and shows what it logs.

#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(not(windows))]
fn main() {
    eprintln!("Deermuda-Client-Launcher is a Windows program (it also runs under Wine). Use deermuda-client-launcher-cli on other systems.");
}

#[cfg(windows)]
fn main() {
    gui::run();
}

#[cfg(windows)]
mod gui {
    use deermuda_launcher::client::{self, Problem};
    use deermuda_launcher::patcher::{self, Error};
    use deermuda_launcher::play::{self, PlayError};
    use deermuda_launcher::rules::Server;
    use deermuda_launcher::session::{self, Login};
    use deermuda_launcher::settings::Settings;
    use deermuda_launcher::spellset::{self, SetFile};
    use deermuda_launcher::symbol::{self, SymbolCheck};
    use deermuda_launcher::theme::{self, Palette, Rgb};
    use deermuda_launcher::tls::ConnectError;
    use deermuda_launcher::{install, sources, trust, TARGETS};
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows_sys::Win32::UI::Controls::{SetWindowTheme, DRAWITEMSTRUCT, NMCUSTOMDRAW, NMHDR};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, IsWindowEnabled, SetFocus};
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    // Control ids.
    const ID_INSTALL: u16 = 101;
    const ID_BROWSE: u16 = 102;
    const ID_SERVER: u16 = 103;
    const ID_PLAY: u16 = 104;
    const ID_RESTORE: u16 = 105;
    const ID_FOLDER: u16 = 107;
    const ID_SYMBOL: u16 = 109;
    const ID_VERIFY: u16 = 110;
    const ID_ACCOUNT: u16 = 111;
    const ID_PASSWORD: u16 = 112;
    const ID_SETSYM: u16 = 113;
    const ID_SYMRESULT: u16 = 114;
    const ID_LOGIN: u16 = 115;
    const ID_LOGOUT: u16 = 116;
    const ID_LOGINSTATE: u16 = 117;
    const ID_LOG: u16 = 118;
    const ID_FAWN: u16 = 119;
    const ID_FAWNHELP: u16 = 120;
    const ID_SETFILE: u16 = 121;
    const ID_SETBROWSE: u16 = 122;
    const ID_USESET: u16 = 123;
    const ID_SETRESULT: u16 = 124;
    /// The four spell lists (antlers, mask, pelt, shapeshift): 125-128.
    const ID_LAYER: u16 = 125;

    /// What the set line says before a set file is chosen.
    const SET_HINT: &str = "Choose a set file (SpellData.cgr). It stays on this PC: only its four spell numbers go to the server.";

    /// The "?" next to "Start as fawn": shown as a tooltip.
    const FAWN_HELP: &str = "Only used the first time you log in with an account name the server doesn't know yet, when the server creates your account.\n\nTicked: your deer starts as a fawn. After the server's fawn time (30 days unless its operator changed it) it grows into an adult deer by itself.\n\nUnticked: your deer starts as an adult.\n\nAn account that already exists keeps its age: this box changes nothing for it. (Older servers ignore it and start everyone as an adult.)";

    // Plain Win32 values (kept local so the code does not depend on how a binding types them).
    const WM_APP_WORK: u32 = 0x8000 + 1; // WM_APP + 1
    const BN_CLICKED: u32 = 0;
    const EN_CHANGE: u32 = 0x0300;
    const EN_KILLFOCUS: u32 = 0x0200;
    const EM_SETLIMITTEXT: u32 = 0x00C5;
    const EM_SETSEL: u32 = 0x00B1;
    const EM_REPLACESEL: u32 = 0x00C2;
    const ES_AUTOHSCROLL: u32 = 0x0080;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_READONLY: u32 = 0x0800;
    const ES_PASSWORD: u32 = 0x0020;
    const BS_PUSHBUTTON: u32 = 0;
    const BS_DEFPUSHBUTTON: u32 = 1;
    const BS_AUTOCHECKBOX: u32 = 3;
    const BM_GETCHECK: u32 = 0x00F0;
    const BM_SETCHECK: u32 = 0x00F1;
    const SS_LEFT: u32 = 0;
    const SS_NOTIFY: u32 = 0x100;
    // tooltips (comctl32)
    const TTS_ALWAYSTIP: u32 = 0x1;
    const TTS_NOPREFIX: u32 = 0x2;
    const TTF_IDISHWND: u32 = 0x1;
    const TTF_SUBCLASS: u32 = 0x10;
    const TTM_SETDELAYTIME: u32 = 0x0400 + 3;
    const TTM_SETMAXTIPWIDTH: u32 = 0x0400 + 24;
    const TTM_ADDTOOLW: u32 = 0x0400 + 50;
    const TTDT_AUTOPOP: usize = 2;
    const TTDT_INITIAL: usize = 3;
    /// The tooltip's lines are at most this wide (px at 96 dpi).
    const TIP_WIDTH: i32 = 360;
    // painting with the user's theme
    const EN_SETFOCUS: u32 = 0x0100;
    const EM_SETMARGINS: u32 = 0x00D3;
    const EC_LEFTMARGIN: usize = 0x1;
    const EC_RIGHTMARGIN: usize = 0x2;
    const SS_OWNERDRAW: u32 = 0xD;
    const NM_CUSTOMDRAW: u32 = (-12i32) as u32;
    const CDDS_PREPAINT: u32 = 0x1;
    const CDRF_DODEFAULT: LRESULT = 0x0;
    const CDRF_SKIPDEFAULT: LRESULT = 0x4;
    const CDIS_SELECTED: u32 = 0x1;
    const CDIS_DISABLED: u32 = 0x4;
    const CDIS_HOT: u32 = 0x40;
    const BM_GETSTATE: u32 = 0x00F2;
    const BST_PUSHED: LRESULT = 0x4;
    const BST_HOT: LRESULT = 0x200;
    const WM_QUERYUISTATE_: u32 = 0x0129;
    const UISF_HIDEFOCUS: LRESULT = 0x1;
    const WM_DWMCOLORIZATIONCOLORCHANGED_: u32 = 0x0320;
    /// Reads the theme once more shortly after Windows announced a change (it may write the accent palette late).
    const THEME_TIMER: usize = 7;
    const SS_ENDELLIPSIS: u32 = 0x4000;
    const SS_PATHELLIPSIS: u32 = 0x8000;
    const MB_OK: u32 = 0;
    const MB_YESNO: u32 = 4;
    const MB_ICONWARNING: u32 = 0x30;
    const MB_ICONQUESTION: u32 = 0x20;
    const MB_DEFBUTTON2: u32 = 0x100;
    const IDYES: i32 = 6;
    const BIF_RETURNONLYFSDIRS: u32 = 0x1;
    const BIF_NEWDIALOGSTYLE: u32 = 0x40;
    // drop-down lists
    const CBS_DROPDOWNLIST: u32 = 0x3;
    const CB_ADDSTRING: u32 = 0x0143;
    const CB_GETCURSEL: u32 = 0x0147;
    const CB_RESETCONTENT: u32 = 0x014B;
    const CB_SETCURSEL: u32 = 0x014E;
    const CB_SETMINVISIBLE: u32 = 0x1701;
    const CBN_SELCHANGE: u32 = 1;
    const WM_CTLCOLORLISTBOX_: u32 = 0x0134;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Something to do again once the player has answered a question (trust this key?).
    #[derive(Clone)]
    enum Retry {
        Login { name: String, pass: String, fawn: bool },
        Play,
        SetSymbol(String),
        UseSet(String),
    }

    /// Messages from the worker thread to the window.
    enum Msg {
        Log(String),
        Status { summary: String, warnings: Vec<String> },
        Refs(usize),
        Originals(String),
        AccessDenied(PathBuf),
        /// The current login (None: logged out).
        LoginState(Option<Login>),
        /// Logged in: forget the typed password.
        ClearPassword,
        /// The server's key isn't trusted yet: ask, then `retry`.
        TrustAsk { server: Server, fingerprint: String, retry: Retry },
        /// The server's key is not the trusted one.
        KeyChanged { server: Server, trusted: String, seen: String, retry: Retry },
        /// The server's answer to "Set symbol" (Ok: set; Err: why not).
        SymbolResult(Result<String, String>),
        /// The server's answer to "Use set".
        SetResult(Result<String, String>),
        Playing(bool),
        Done,
    }

    static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());
    static mut MAIN_HWND: usize = 0;

    fn post(m: Msg) {
        if let Ok(mut q) = QUEUE.lock() {
            q.push(m);
        }
        unsafe {
            PostMessageW(MAIN_HWND as HWND, WM_APP_WORK, 0, 0);
        }
    }

    struct Ui {
        hwnd: HWND,
        install: HWND,
        server: HWND,
        originals: HWND,
        symbol: HWND,
        account: HWND,
        password: HWND,
        /// "Start as fawn (new accounts only)".
        fawn: HWND,
        login_state: HWND,
        sym_result: HWND,
        /// The set file's path, the spell lists (antlers, mask, pelt, shapeshift) and the answer line.
        set_file: HWND,
        layers: [HWND; 4],
        set_result: HWND,
        /// The set file read last, and from where (only its numbers are kept; the file is never changed).
        set: Option<(PathBuf, SetFile)>,
        status: HWND,
        refs: HWND,
        log: HWND,
        play: HWND,
        logout: HWND,
        buttons: Vec<HWND>,
        source_folder: Option<PathBuf>,
        busy: bool,
        playing: bool,
        logged_in: bool,
        /// Started when the current job has finished (after the player answered a question).
        queued: Option<Retry>,
    }

    thread_local! {
        static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
        static LOG_HWND: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// The colours in use and their brushes (replaced when Windows' theme or accent changes).
    #[derive(Clone, Copy)]
    struct Look {
        pal: Palette,
        window: HBRUSH,
        field: HBRUSH,
        field_focused: HBRUSH,
    }

    /// A text field: the edit control sits inside a frame the window paints (rounded, with Windows 11's underline).
    #[derive(Clone, Copy)]
    struct Field {
        edit: usize,
        frame: RECT,
        underline: bool,
    }

    /// Controls the window paints itself (through custom draw, so they stay real buttons and checkboxes).
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Painted {
        Button,
        /// Play: in the accent colour.
        Primary,
        Check,
    }

    // Everything here is only touched by the window's own thread; read while painting, so kept out of `UI` (which
    // a handler may be holding when the controls ask how to paint).
    thread_local! {
        static LOOK: Cell<Option<Look>> = const { Cell::new(None) };
        static FIELDS: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
        static HINTS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        /// The drop-down lists (dark or light like the window).
        static COMBOS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        static PAINTED: RefCell<Vec<(usize, Painted)>> = const { RefCell::new(Vec::new()) };
        static TIP: Cell<usize> = const { Cell::new(0) };
        /// The "?" next to "Start as fawn".
        static HELP: Cell<usize> = const { Cell::new(0) };
        static FONT: Cell<usize> = const { Cell::new(0) };
        static SCALE: Cell<f32> = const { Cell::new(1.0) };
    }

    fn look() -> Option<Look> {
        LOOK.with(|l| l.get())
    }

    /// Logical pixels (96 dpi) to device pixels.
    fn px(v: i32) -> i32 {
        (v as f32 * SCALE.with(|s| s.get())).round() as i32
    }

    fn painted_kind(h: HWND) -> Option<Painted> {
        PAINTED.with(|p| p.borrow().iter().find(|(c, _)| *c == h as usize).map(|(_, k)| *k))
    }

    /// The Windows build number (0 if unknown), from ntdll (GetVersionEx lies to programs without a manifest entry).
    fn os_build() -> u32 {
        #[repr(C)]
        struct OsVersionInfoW {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            csd: [u16; 128],
        }
        unsafe {
            let ntdll = GetModuleHandleW(w("ntdll.dll").as_ptr());
            if ntdll.is_null() {
                return 0;
            }
            let Some(f) = GetProcAddress(ntdll, c"RtlGetVersion".as_ptr() as *const u8) else { return 0 };
            let f: unsafe extern "system" fn(*mut OsVersionInfoW) -> i32 = std::mem::transmute(f);
            let mut v: OsVersionInfoW = std::mem::zeroed();
            v.size = std::mem::size_of::<OsVersionInfoW>() as u32;
            if f(&mut v) == 0 {
                v.build
            } else {
                0
            }
        }
    }

    /// A Windows DLL (already loaded, or loaded from System32 only).
    unsafe fn system_dll(name: &str) -> HMODULE {
        let n = w(name);
        let m = GetModuleHandleW(n.as_ptr());
        if !m.is_null() {
            return m;
        }
        LoadLibraryExW(n.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32)
    }

    /// The parts Windows draws itself in dark or light like the rest: the title bar, the log's scroll bar, the
    /// tooltip and right-click menus. The title bar through DWM (documented, Windows 10 1809 and later). Scroll bars
    /// and menus through uxtheme's dark-mode switches, which Windows exports by number only (since 1903; Notepad++ and
    /// many other programs use them): called only on Windows versions that have them, never under Wine.
    unsafe fn theme_native_parts(hwnd: HWND, p: &Palette) {
        let dark = p.dark && !p.high_contrast;
        let build = os_build();
        if build >= 17763 {
            let dwm = system_dll("dwmapi.dll");
            if !dwm.is_null() {
                if let Some(f) = GetProcAddress(dwm, c"DwmSetWindowAttribute".as_ptr() as *const u8) {
                    let f: unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32 = std::mem::transmute(f);
                    let v: i32 = dark as i32;
                    // DWMWA_USE_IMMERSIVE_DARK_MODE: 20 since Windows 10 20H1, 19 before.
                    if f(hwnd, 20, &v as *const i32 as *const c_void, 4) != 0 {
                        f(hwnd, 19, &v as *const i32 as *const c_void, 4);
                    }
                }
            }
        }
        let edits: Vec<usize> = FIELDS.with(|f| f.borrow().iter().map(|x| x.edit).collect());
        let combos: Vec<usize> = COMBOS.with(|c| c.borrow().clone());
        if build >= 18362 && !install::is_wine() {
            let ux = system_dll("uxtheme.dll");
            if !ux.is_null() {
                // 135: SetPreferredAppMode (2 = dark, 3 = light, 0 = Windows decides, for high contrast).
                if let Some(f) = GetProcAddress(ux, 135usize as *const u8) {
                    let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
                    f(if p.high_contrast {
                        0
                    } else if dark {
                        2
                    } else {
                        3
                    });
                }
                // 133: AllowDarkModeForWindow.
                if let Some(f) = GetProcAddress(ux, 133usize as *const u8) {
                    let f: unsafe extern "system" fn(HWND, bool) -> u8 = std::mem::transmute(f);
                    f(hwnd, dark);
                    for e in edits.iter().chain(&combos) {
                        f(*e as HWND, dark);
                    }
                }
                // 136: FlushMenuThemes.
                if let Some(f) = GetProcAddress(ux, 136usize as *const u8) {
                    let f: unsafe extern "system" fn() = std::mem::transmute(f);
                    f();
                }
            }
        }
        let name = if p.high_contrast {
            None
        } else if dark {
            Some(w("DarkMode_Explorer"))
        } else {
            Some(w("Explorer"))
        };
        let name_ptr = name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
        let log = LOG_HWND.with(|c| c.get()) as HWND;
        if !log.is_null() {
            SetWindowTheme(log, name_ptr, std::ptr::null());
        }
        let tip = TIP.with(|c| c.get()) as HWND;
        if !tip.is_null() {
            SetWindowTheme(tip, if dark { name_ptr } else { std::ptr::null() }, std::ptr::null());
        }
        // drop-down lists: Windows' dark look for them is "DarkMode_CFD"; their open list takes WM_CTLCOLORLISTBOX
        let cfd = w("DarkMode_CFD");
        for c in &combos {
            SetWindowTheme(*c as HWND, if dark { cfd.as_ptr() } else { name_ptr }, std::ptr::null());
        }
    }

    /// Read Windows' theme and accent colour and repaint everything with them: at start, and whenever the user
    /// changes them (dark/light mode, accent colour, high contrast).
    unsafe fn apply_theme(hwnd: HWND) {
        let pal = theme::current();
        let old = look();
        if old.map(|o| o.pal) == Some(pal) {
            return;
        }
        let brush = |c: Rgb| CreateSolidBrush(c.colorref());
        LOOK.with(|l| l.set(Some(Look { pal, window: brush(pal.window), field: brush(pal.field), field_focused: brush(pal.field_focused) })));
        if let Some(o) = old {
            DeleteObject(o.window as HGDIOBJ);
            DeleteObject(o.field as HGDIOBJ);
            DeleteObject(o.field_focused as HGDIOBJ);
        }
        theme_native_parts(hwnd, &pal);
        RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME);
    }

    unsafe fn solid(hdc: HDC, r: &RECT, c: Rgb) {
        let b = CreateSolidBrush(c.colorref());
        FillRect(hdc, r, b);
        DeleteObject(b as HGDIOBJ);
    }

    /// A rectangle with Windows 11's 4 px rounded corners: filled with `fill` (None: only the outline), outlined
    /// `width` px wide with `border`, all inside `r`.
    unsafe fn rounded(hdc: HDC, r: &RECT, fill: Option<Rgb>, border: Rgb, width: i32) {
        let pen = CreatePen(PS_INSIDEFRAME, width, border.colorref());
        let brush = match fill {
            Some(c) => CreateSolidBrush(c.colorref()),
            None => GetStockObject(NULL_BRUSH) as HBRUSH,
        };
        let op = SelectObject(hdc, pen as HGDIOBJ);
        let ob = SelectObject(hdc, brush as HGDIOBJ);
        let d = px(8);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, d, d);
        SelectObject(hdc, op);
        SelectObject(hdc, ob);
        DeleteObject(pen as HGDIOBJ);
        if fill.is_some() {
            DeleteObject(brush as HGDIOBJ);
        }
    }

    /// `s` in the window's font; returns the rectangle the text needed when `flags` has DT_CALCRECT.
    unsafe fn text(hdc: HDC, s: &str, r: &RECT, c: Rgb, flags: u32) -> RECT {
        let mut r = *r;
        let mut ws: Vec<u16> = s.encode_utf16().collect();
        SetBkMode(hdc, TRANSPARENT as _);
        SetTextColor(hdc, c.colorref());
        let of = SelectObject(hdc, FONT.with(|f| f.get()) as HGDIOBJ);
        DrawTextW(hdc, ws.as_mut_ptr(), ws.len() as i32, &mut r, flags as _);
        SelectObject(hdc, of);
        r
    }

    /// Paint into a memory bitmap first, then copy: no flicker when a button changes state.
    unsafe fn buffered(hdc: HDC, rc: &RECT, paint: impl FnOnce(HDC, &RECT)) {
        let (wd, ht) = (rc.right - rc.left, rc.bottom - rc.top);
        if wd <= 0 || ht <= 0 {
            return;
        }
        let mdc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, wd, ht);
        let old = SelectObject(mdc, bmp as HGDIOBJ);
        paint(mdc, &RECT { left: 0, top: 0, right: wd, bottom: ht });
        BitBlt(hdc, rc.left, rc.top, wd, ht, mdc, 0, 0, SRCCOPY);
        SelectObject(mdc, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mdc);
    }

    /// A push button or the checkbox, in the theme's colours. They stay real Windows buttons (keyboard, screen
    /// readers, BM_GETCHECK); only their look is painted here (comctl32's custom draw).
    unsafe fn paint_button(h: HWND, kind: Painted, cd: &NMCUSTOMDRAW, p: &Palette) {
        let st = SendMessageW(h, BM_GETSTATE, 0, 0);
        let disabled = cd.uItemState & CDIS_DISABLED != 0 || IsWindowEnabled(h) == 0;
        let pressed = !disabled && (st & BST_PUSHED != 0 || cd.uItemState & CDIS_SELECTED != 0);
        let hot = !disabled && (st & BST_HOT != 0 || cd.uItemState & CDIS_HOT != 0);
        // Like Windows: the focus ring only after the keyboard was used.
        let focus = GetFocus() == h && SendMessageW(h, WM_QUERYUISTATE_, 0, 0) & UISF_HIDEFOCUS == 0;
        let label = get_text(h);
        buffered(cd.hdc, &cd.rc, |dc, r| {
            solid(dc, r, p.window);
            if kind == Painted::Check {
                let checked = SendMessageW(h, BM_GETCHECK, 0, 0) == 1;
                let size = px(16);
                let top = r.top + (r.bottom - r.top - size) / 2;
                let bx = RECT { left: r.left + px(1), top, right: r.left + px(1) + size, bottom: top + size };
                if checked {
                    let fill = if disabled {
                        p.accent_disabled
                    } else if pressed {
                        p.accent_pressed
                    } else if hot {
                        p.accent_hover
                    } else {
                        p.accent
                    };
                    rounded(dc, &bx, Some(fill), fill, 1);
                    let mark = if disabled { p.on_accent_disabled } else { p.on_accent };
                    let pen = CreatePen(PS_SOLID, (size as f32 / 8.0).round().max(1.0) as i32, mark.colorref());
                    let op = SelectObject(dc, pen as HGDIOBJ);
                    let pt = |x: f32, y: f32| POINT { x: bx.left + (x * size as f32).round() as i32, y: bx.top + (y * size as f32).round() as i32 };
                    let pts = [pt(0.26, 0.52), pt(0.43, 0.69), pt(0.76, 0.33)];
                    Polyline(dc, pts.as_ptr(), pts.len() as i32);
                    SelectObject(dc, op);
                    DeleteObject(pen as HGDIOBJ);
                } else {
                    let fill = if disabled {
                        p.button_disabled
                    } else if pressed {
                        p.button_pressed
                    } else if hot {
                        p.button_hover
                    } else {
                        p.field
                    };
                    rounded(dc, &bx, Some(fill), if disabled { p.text_disabled } else { p.field_underline }, 1);
                }
                let tr = RECT { left: bx.right + px(8), ..*r };
                let fg = if disabled { p.text_disabled } else { p.text };
                let flags = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                text(dc, &label, &tr, fg, flags);
                if focus {
                    let need = text(dc, &label, &tr, fg, flags | DT_CALCRECT);
                    let ring = RECT { left: r.left, top: r.top, right: (need.right + px(3)).min(r.right), bottom: r.bottom };
                    rounded(dc, &ring, None, p.focus, 1);
                }
                return;
            }
            let (fill, border, mut fg) = if kind == Painted::Primary {
                let f = if disabled {
                    p.accent_disabled
                } else if pressed {
                    p.accent_pressed
                } else if hot {
                    p.accent_hover
                } else {
                    p.accent
                };
                (f, f, if disabled { p.on_accent_disabled } else { p.on_accent })
            } else {
                let f = if disabled {
                    p.button_disabled
                } else if pressed {
                    p.button_pressed
                } else if hot {
                    p.button_hover
                } else {
                    p.button
                };
                (f, p.button_border, if disabled { p.text_disabled } else { p.button_text })
            };
            if pressed {
                fg = fg.mix(fill, 0.25);
            }
            rounded(dc, r, Some(fill), border, 1);
            if focus {
                rounded(dc, r, None, p.focus, 2);
            }
            text(dc, &label, r, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        });
    }

    /// The "?": a small circled question mark.
    unsafe fn paint_help(di: &DRAWITEMSTRUCT, p: &Palette) {
        buffered(di.hDC, &di.rcItem, |dc, r| {
            solid(dc, r, p.window);
            let pen = CreatePen(PS_INSIDEFRAME, 1, p.text_secondary.colorref());
            let op = SelectObject(dc, pen as HGDIOBJ);
            let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
            Ellipse(dc, r.left, r.top, r.right, r.bottom);
            SelectObject(dc, op);
            SelectObject(dc, ob);
            DeleteObject(pen as HGDIOBJ);
            text(dc, "?", r, p.text_secondary, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        });
    }

    /// A text field's frame: rounded, with the bottom edge Windows 11 draws stronger (in the accent colour, 2 px,
    /// while the field has the keyboard focus).
    unsafe fn paint_field(hdc: HDC, f: &Field, focused: bool, p: &Palette) {
        let focused = focused && f.underline;
        rounded(hdc, &f.frame, Some(if focused { p.field_focused } else { p.field }), p.field_border, 1);
        if f.underline {
            let (c, t) = if focused { (p.accent, 2) } else { (p.field_underline, 1) };
            let line = RECT { left: f.frame.left + px(2), top: f.frame.bottom - t, right: f.frame.right - px(2), bottom: f.frame.bottom };
            solid(hdc, &line, c);
        }
    }

    /// A text field: the edit control (borderless, in the field's colours) inside a frame the window paints.
    unsafe fn field(parent: HWND, style: u32, x: i32, y: i32, cx: i32, cy: i32, id: u16, font: HFONT, text_h: i32) -> HWND {
        let frame = RECT { left: px(x), top: px(y), right: px(x + cx), bottom: px(y + cy) };
        let multiline = style & ES_MULTILINE != 0;
        let r = if multiline {
            // room for the scroll bar inside the rounded corners
            RECT { left: frame.left + px(6), top: frame.top + px(5), right: frame.right - px(2), bottom: frame.bottom - px(5) }
        } else {
            let top = frame.top + (frame.bottom - frame.top - text_h) / 2;
            RECT { left: frame.left + px(8), top, right: frame.right - px(8), bottom: top + text_h }
        };
        let h = CreateWindowExW(0, w("EDIT").as_ptr(), w("").as_ptr(), WS_CHILD | WS_VISIBLE | style, r.left, r.top, r.right - r.left, r.bottom - r.top, parent, id as usize as HMENU, GetModuleHandleW(std::ptr::null()), std::ptr::null());
        SendMessageW(h, WM_SETFONT, font as WPARAM, 1);
        if !multiline {
            SendMessageW(h, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, 0);
        }
        FIELDS.with(|f| f.borrow_mut().push(Field { edit: h as usize, frame, underline: !multiline }));
        h
    }

    /// The field's frame and background change with the keyboard focus.
    unsafe fn refresh_field(hwnd: HWND, edit: HWND) {
        if let Some(f) = FIELDS.with(|f| f.borrow().iter().find(|x| x.edit == edit as usize).copied()) {
            InvalidateRect(hwnd, &f.frame, 1);
            InvalidateRect(edit, std::ptr::null(), 1);
        }
    }

    /// Run `f` on the UI state. Controls notify the window synchronously while a handler is still running (e.g.
    /// EN_CHANGE from the log while text is appended); such nested calls are skipped instead of double-borrowing.
    fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        UI.with(|u| match u.try_borrow_mut() {
            Ok(mut g) => g.as_mut().map(f),
            Err(_) => None,
        })
    }

    fn get_text(h: HWND) -> String {
        unsafe {
            let n = GetWindowTextLengthW(h);
            let mut buf = vec![0u16; n as usize + 1];
            let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
            String::from_utf16_lossy(&buf[..got.max(0) as usize])
        }
    }

    fn set_text(h: HWND, s: &str) {
        unsafe {
            SetWindowTextW(h, w(s).as_ptr());
        }
    }

    fn append_log(log: HWND, s: &str) {
        unsafe {
            let mut len = GetWindowTextLengthW(log);
            if len > 200_000 {
                SetWindowTextW(log, w("").as_ptr());
                len = 0;
            }
            SendMessageW(log, EM_SETSEL, len as WPARAM, len as LPARAM);
            let line = format!("{}\r\n", s.replace("\r\n", "\n").replace('\n', "\r\n"));
            SendMessageW(log, EM_REPLACESEL, 0, w(&line).as_ptr() as LPARAM);
        }
    }

    fn message_box(hwnd: HWND, text: &str, flags: u32) -> i32 {
        unsafe { MessageBoxW(hwnd, w(text).as_ptr(), w("Deermuda-Client-Launcher").as_ptr(), flags) }
    }

    fn install_path(ui: &Ui) -> PathBuf {
        PathBuf::from(get_text(ui.install).trim())
    }

    fn server_of(ui: &Ui) -> Result<Server, String> {
        Server::parse(&get_text(ui.server))
    }

    fn is_checked(h: HWND) -> bool {
        unsafe { SendMessageW(h, BM_GETCHECK, 0, 0) == 1 }
    }

    fn save_settings(ui: &Ui) {
        let s = Settings {
            install: get_text(ui.install).trim().to_string(),
            server: get_text(ui.server).trim().to_string(),
            source_folder: ui.source_folder.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
            symbol: get_text(ui.symbol).trim().to_string(),
            account: get_text(ui.account).trim().to_string(),
            start_as_fawn: is_checked(ui.fawn),
            set_file: get_text(ui.set_file).trim().to_string(),
        };
        let _ = s.save();
    }

    fn set_busy(ui: &mut Ui, busy: bool) {
        ui.busy = busy;
        unsafe {
            for b in &ui.buttons {
                EnableWindow(*b, if busy { 0 } else { 1 });
            }
            let has_server = !get_text(ui.server).trim().is_empty();
            EnableWindow(ui.play, if !busy && has_server { 1 } else { 0 });
            EnableWindow(ui.logout, if !busy && ui.logged_in { 1 } else { 0 });
        }
    }

    /// Run `job` on a worker thread; the UI is disabled until it posts Done.
    fn start_job(ui: &mut Ui, job: impl FnOnce() + Send + 'static) {
        if ui.busy {
            return;
        }
        set_busy(ui, true);
        std::thread::spawn(move || {
            job();
            post(Msg::Done);
        });
    }

    fn worker_log(s: String) {
        post(Msg::Log(s));
    }

    fn originals_label(install: &Path, folder: Option<&Path>) -> String {
        let o = sources::gather(install, folder, &mut |_| {});
        let missing = o.missing();
        if missing.is_empty() {
            let mut kinds: Vec<&str> = o
                .files
                .values()
                .map(|v| {
                    if v.source.starts_with("kept") {
                        "kept copies"
                    } else if v.source.starts_with("client") {
                        "client web cache"
                    } else {
                        "chosen folder"
                    }
                })
                .collect();
            kinds.sort();
            kinds.dedup();
            format!("Originals: all 4 available ({})", kinds.join(", "))
        } else {
            format!("Originals: missing {}", missing.join(", "))
        }
    }

    /// Status + verify + originals, read from the files; and the saved login for `server`.
    fn refresh_job(install: PathBuf, folder: Option<PathBuf>, server: Option<Server>) -> impl FnOnce() + Send + 'static {
        move || {
            if let Some(s) = &server {
                post(Msg::LoginState(session::load().filter(|l| l.is_for(s))));
            }
            if !install::is_valid_install(&install) {
                post(Msg::Status { summary: "no game folder selected".into(), warnings: vec![install::explain_invalid(&install)] });
                post(Msg::Refs(usize::MAX));
                return;
            }
            let st = patcher::status(&install, TARGETS);
            post(Msg::Status { summary: st.summary, warnings: st.warnings });
            post(Msg::Originals(originals_label(&install, folder.as_deref())));
            post(Msg::Refs(patcher::verify(&install).len()));
        }
    }

    fn refresh(ui: &mut Ui) {
        let server = server_of(ui).ok();
        if server.is_none() {
            show_login(ui, None);
        }
        let job = refresh_job(install_path(ui), ui.source_folder.clone(), server);
        start_job(ui, job);
    }

    /// A failed call to the server, turned into what the window shows or asks.
    fn report_problem(server: &Server, p: Problem, retry: Retry) {
        match p {
            Problem::Untrusted => match deermuda_launcher::tls::probe(server, std::time::Duration::from_secs(15)) {
                Ok(fp) => post(Msg::TrustAsk { server: server.clone(), fingerprint: fp, retry }),
                Err(e) => worker_log(format!("ERROR: {e}")),
            },
            Problem::Connect(ConnectError::KeyChanged { trusted, seen }) => post(Msg::KeyChanged { server: server.clone(), trusted, seen, retry }),
            Problem::Ended(why) => {
                let _ = session::clear();
                post(Msg::LoginState(None));
                worker_log(why);
            }
            p => worker_log(format!("ERROR: {p}")),
        }
    }

    fn login_job(server: Server, name: String, pass: String, fawn: bool) -> impl FnOnce() + Send + 'static {
        move || match client::login(&server, &name, &pass, fawn) {
            Ok((l, welcome)) => {
                post(Msg::ClearPassword);
                match session::save(&l) {
                    Ok(()) => worker_log(format!("Logged in as {} on {} (symbol {}). The launcher keeps a login token, never your password.", l.name, server.http_authority(), l.symbol)),
                    Err(e) => worker_log(format!("Logged in, but the login can't be saved on this PC ({e}): you will have to log in again next time.")),
                }
                if let Some(w) = welcome.describe(fawn) {
                    worker_log(w);
                }
                post(Msg::LoginState(Some(l)));
            }
            Err(p) => report_problem(&server, p, Retry::Login { name, pass, fawn }),
        }
    }

    fn play_job(o: play::Options) -> impl FnOnce() + Send + 'static {
        move || {
            let server = o.server.clone();
            post(Msg::Playing(true));
            let r = play::play(&o, Arc::new(worker_log));
            post(Msg::Playing(false));
            match r {
                Ok(()) => {}
                Err(PlayError::NeedTrust(fp)) => post(Msg::TrustAsk { server: server.clone(), fingerprint: fp, retry: Retry::Play }),
                Err(PlayError::NeedLogin(why)) => {
                    post(Msg::LoginState(None));
                    worker_log(format!("{why} Enter your account name and password, then press Log in."));
                }
                Err(PlayError::KeyChanged { trusted, seen }) => post(Msg::KeyChanged { server: server.clone(), trusted, seen, retry: Retry::Play }),
                Err(PlayError::AccessDenied(p)) => post(Msg::AccessDenied(p)),
                Err(PlayError::Failed(e)) => worker_log(format!("ERROR: {e}")),
            }
            refresh_job(o.install.clone(), o.source_folder.clone(), Some(server))();
        }
    }

    fn symbol_job(server: Server, sym: String) -> impl FnOnce() + Send + 'static {
        move || {
            let Some(l) = session::load().filter(|l| l.is_for(&server)) else {
                return post(Msg::SymbolResult(Err("Log in first.".into())));
            };
            match client::set_symbol(&server, &l, &sym) {
                Ok(m) => {
                    post(Msg::SymbolResult(Ok(m)));
                    // the login as the server now has it (with the new symbol)
                    if let Ok(now) = client::check(&server, &l) {
                        let _ = session::save(&now);
                        post(Msg::LoginState(Some(now)));
                    }
                }
                Err(p @ (Problem::Untrusted | Problem::Ended(_) | Problem::Connect(ConnectError::KeyChanged { .. }))) => {
                    post(Msg::SymbolResult(Err(p.to_string())));
                    report_problem(&server, p, Retry::SetSymbol(sym));
                }
                Err(p) => post(Msg::SymbolResult(Err(p.to_string()))),
            }
        }
    }

    fn set_job(server: Server, set: String) -> impl FnOnce() + Send + 'static {
        move || {
            let Some(l) = session::load().filter(|l| l.is_for(&server)) else {
                return post(Msg::SetResult(Err("Log in first.".into())));
            };
            match client::set_set(&server, &l, &set) {
                Ok(m) => post(Msg::SetResult(Ok(m))),
                Err(p @ (Problem::Untrusted | Problem::Ended(_) | Problem::Connect(ConnectError::KeyChanged { .. }))) => {
                    post(Msg::SetResult(Err(p.to_string())));
                    report_problem(&server, p, Retry::UseSet(set));
                }
                Err(p) => post(Msg::SetResult(Err(p.to_string()))),
            }
        }
    }

    fn run_retry(ui: &mut Ui, r: Retry) {
        match r {
            Retry::UseSet(set) => match server_of(ui) {
                Ok(s) => start_job(ui, set_job(s, set)),
                Err(e) => append_log(ui.log, &format!("Server: {e}")),
            },
            Retry::Login { name, pass, fawn } => match server_of(ui) {
                Ok(s) => start_job(ui, login_job(s, name, pass, fawn)),
                Err(e) => append_log(ui.log, &format!("Server: {e}")),
            },
            Retry::Play => on_play(ui),
            Retry::SetSymbol(sym) => match server_of(ui) {
                Ok(s) => start_job(ui, symbol_job(s, sym)),
                Err(e) => append_log(ui.log, &format!("Server: {e}")),
            },
        }
    }

    fn on_login(ui: &mut Ui) {
        let server = match server_of(ui) {
            Ok(s) => s,
            Err(e) => return append_log(ui.log, &format!("Server: {e}")),
        };
        let (name, pass) = (get_text(ui.account).trim().to_string(), get_text(ui.password));
        if name.is_empty() || pass.is_empty() {
            return append_log(ui.log, "Enter your account name and password, then press Log in.");
        }
        save_settings(ui);
        let fawn = is_checked(ui.fawn);
        append_log(ui.log, &format!("--- Log in to {} as {name} (encrypted)", server.http_authority()));
        start_job(ui, login_job(server, name, pass, fawn));
    }

    fn on_logout(ui: &mut Ui) {
        let server = server_of(ui).ok();
        append_log(ui.log, "--- Log out");
        start_job(ui, move || {
            if let Some(l) = session::load() {
                if let Some(s) = server.filter(|s| l.is_for(s)) {
                    if let Err(e) = client::logout(&s, &l) {
                        worker_log(format!("The server wasn't told ({e}); the login is forgotten on this PC anyway."));
                    }
                }
            }
            match session::clear() {
                Ok(()) => worker_log("Logged out.".into()),
                Err(e) => worker_log(format!("ERROR: {e}")),
            }
            post(Msg::LoginState(None));
        });
    }

    fn on_play(ui: &mut Ui) {
        let server = match server_of(ui) {
            Ok(s) => s,
            Err(e) => return append_log(ui.log, &format!("Server: {e}")),
        };
        let inst = install_path(ui);
        if !install::is_valid_install(&inst) {
            return append_log(ui.log, &install::explain_invalid(&inst));
        }
        save_settings(ui);
        let mut o = play::Options::new(inst, server);
        o.source_folder = ui.source_folder.clone();
        append_log(ui.log, &format!("--- Play on {}", o.server.http_authority()));
        start_job(ui, play_job(o));
    }

    fn on_restore(ui: &mut Ui) {
        let inst = install_path(ui);
        if !install::is_valid_install(&inst) {
            append_log(ui.log, &install::explain_invalid(&inst));
            return;
        }
        append_log(ui.log, "--- Restore default");
        let folder = ui.source_folder.clone();
        start_job(ui, move || {
            match patcher::restore(&inst, TARGETS, &mut worker_log) {
                Ok(_) => worker_log("Restore finished: every patched file is byte-identical to the original (SHA-256 checked).".into()),
                Err(Error::AccessDenied(p)) => post(Msg::AccessDenied(p)),
                Err(e) => worker_log(format!("ERROR: {e}")),
            }
            refresh_job(inst, folder, None)();
        });
    }

    fn on_verify(ui: &mut Ui) {
        let inst = install_path(ui);
        append_log(ui.log, "--- Verify: scanning every graph and local copy for original hosts the game uses (text the player reads is left as the game ships it and not counted)");
        start_job(ui, move || {
            let hits = patcher::verify(&inst);
            for (f, h) in hits.iter().take(300) {
                worker_log(format!("{f} @{:#x}: {} [{}]", h.offset, h.host, h.context));
            }
            if hits.len() > 300 {
                worker_log(format!("... and {} more", hits.len() - 300));
            }
            post(Msg::Refs(hits.len()));
        });
    }

    fn browse_folder(owner: HWND, title: &str) -> Option<PathBuf> {
        unsafe {
            let mut name = vec![0u16; 260];
            let t = w(title);
            let bi = BROWSEINFOW {
                hwndOwner: owner,
                pidlRoot: std::ptr::null_mut(),
                pszDisplayName: name.as_mut_ptr(),
                lpszTitle: t.as_ptr(),
                ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
                lpfn: None,
                lParam: 0,
                iImage: 0,
            };
            let pidl = SHBrowseForFolderW(&bi);
            if pidl.is_null() {
                return None;
            }
            let mut buf = vec![0u16; 1024];
            let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
            CoTaskMemFree(pidl as *const c_void);
            if ok == 0 {
                return None;
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
        }
    }

    fn on_browse(ui: &mut Ui) {
        if let Some(p) = browse_folder(ui.hwnd, "Select the The Endless Forest 3 folder (it contains ForestViewer.exe)") {
            set_text(ui.install, &p.display().to_string());
            if !install::is_valid_install(&p) {
                append_log(ui.log, &install::explain_invalid(&p));
            }
            save_settings(ui);
            refresh(ui);
        }
    }

    fn on_folder(ui: &mut Ui) {
        if let Some(p) = browse_folder(ui.hwnd, "Folder on this PC with the game's original startup files") {
            append_log(ui.log, &format!("Source folder: {}", p.display()));
            ui.source_folder = Some(p);
            save_settings(ui);
            refresh(ui);
        }
    }

    /// The Windows file dialog for a set file (`*.cgr`). Only picks a path: nothing is opened here.
    fn choose_set_file(owner: HWND, current: &str) -> Option<PathBuf> {
        use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
        let filter: Vec<u16> = "Set files (SpellData.cgr)\0*.cgr\0All files\0*.*\0\0".encode_utf16().collect();
        let title = w("Choose a set file (SpellData.cgr)");
        let mut buf = vec![0u16; 1024];
        let start = Path::new(current).parent().filter(|d| d.is_dir()).map(|d| w(&d.display().to_string()));
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrInitialDir = start.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_DONTADDTORECENT;
        if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    }

    /// "1st" is the top of a list.
    fn place(k: usize) -> String {
        match k {
            1 => "top".into(),
            k if k % 100 / 10 == 1 => format!("{k}th"),
            k if k % 10 == 1 => format!("{k}st"),
            k if k % 10 == 2 => format!("{k}nd"),
            k if k % 10 == 3 => format!("{k}rd"),
            k => format!("{k}th"),
        }
    }

    /// The set the four lists show (`antlers,mask,pelt,shapeshift`), if a set file is loaded.
    fn chosen_set(ui: &Ui) -> Option<String> {
        let (_, f) = ui.set.as_ref()?;
        let mut choice: spellset::Choice = [None; 4];
        for (slot, c) in ui.layers.iter().enumerate() {
            // item 0 is "none"; item k is the k-th spell from the top
            let sel = unsafe { SendMessageW(*c, CB_GETCURSEL, 0, 0) };
            choice[slot] = usize::try_from(sel).ok().and_then(|k| k.checked_sub(1));
        }
        Some(f.set(&choice))
    }

    /// Read the set file at `path` (only read, at most 64 KB) and fill the four lists, with the spells the game
    /// showed chosen. `quiet`: at start, nothing in the log.
    fn load_set_file(ui: &mut Ui, path: &Path, quiet: bool) {
        for c in &ui.layers {
            unsafe {
                SendMessageW(*c, CB_RESETCONTENT, 0, 0);
            }
        }
        ui.set = None;
        let f = match SetFile::read(path) {
            Ok(f) => f,
            Err(e) => {
                set_text(ui.set_result, &e);
                if !quiet {
                    append_log(ui.log, &format!("Set file: {e}"));
                }
                return;
            }
        };
        let choice = f.default_choice();
        for (slot, c) in ui.layers.iter().enumerate() {
            unsafe {
                SendMessageW(*c, CB_ADDSTRING, 0, w("none").as_ptr() as LPARAM);
                for (k, v) in f.layers(slot).iter().enumerate() {
                    SendMessageW(*c, CB_ADDSTRING, 0, w(&format!("{v} ({})", place(k + 1))).as_ptr() as LPARAM);
                }
                SendMessageW(*c, CB_SETCURSEL, choice[slot].map_or(0, |k| k + 1), 0);
            }
        }
        let name = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let set = f.set(&choice);
        if !quiet {
            append_log(ui.log, &format!("Set file{}: the game shows the set {set}. Each spell list, top first:", if name.is_empty() { String::new() } else { format!(" in \"{name}\"") }));
            for (slot, n) in spellset::SLOTS.iter().enumerate() {
                let l = f.layers(slot);
                append_log(ui.log, &format!("  {n}: {}", if l.is_empty() { "(none)".to_string() } else { l.join(" ") }));
            }
        }
        set_text(ui.set_result, &format!("Set {set}: what the game shows with this file. Choose other spells from its lists if you like, then press Use set."));
        ui.set = Some((path.to_path_buf(), f));
    }

    fn on_set_browse(ui: &mut Ui) {
        if let Some(p) = choose_set_file(ui.hwnd, get_text(ui.set_file).trim()) {
            set_text(ui.set_file, &p.display().to_string());
            load_set_file(ui, &p, false);
            save_settings(ui);
        }
    }

    /// A path typed (or pasted) into the set file field.
    fn on_set_file_changed(ui: &mut Ui) {
        let typed = PathBuf::from(get_text(ui.set_file).trim());
        if ui.set.as_ref().is_some_and(|(p, _)| *p == typed) {
            return;
        }
        if typed.as_os_str().is_empty() {
            for c in &ui.layers {
                unsafe {
                    SendMessageW(*c, CB_RESETCONTENT, 0, 0);
                }
            }
            ui.set = None;
            set_text(ui.set_result, SET_HINT);
        } else {
            load_set_file(ui, &typed, false);
        }
        save_settings(ui);
    }

    fn on_layer_changed(ui: &mut Ui) {
        if let Some(set) = chosen_set(ui) {
            set_text(ui.set_result, &format!("Set {set}. Press Use set to wear it from your next login."));
        }
    }

    /// "Use set": ask the server, as the logged-in account, for the set the lists show. Only the four numbers are
    /// sent; the server checks them and its answer appears under the lists and in the log.
    fn on_use_set(ui: &mut Ui) {
        if ui.busy {
            return;
        }
        let say = |ui: &Ui, s: &str| {
            set_text(ui.set_result, s);
            append_log(ui.log, &format!("Use set: {s}"));
        };
        let server = match server_of(ui) {
            Ok(s) => s,
            Err(e) => return say(ui, &format!("Server: {e}")),
        };
        // a path typed but not yet read (the field still has the focus)
        on_set_file_changed(ui);
        let Some(set) = chosen_set(ui) else { return say(ui, "Choose a set file first.") };
        if !ui.logged_in {
            return say(ui, "Log in first.");
        }
        save_settings(ui);
        set_text(ui.set_result, &format!("Asking {} for the set {set}...", server.http_authority()));
        append_log(ui.log, &format!("--- Use set {set} on {} (only these four numbers are sent)", server.http_authority()));
        start_job(ui, set_job(server, set));
    }

    fn on_symbol_changed(ui: &mut Ui) {
        if let SymbolCheck::Warning(wn) = symbol::check(&get_text(ui.symbol)) {
            set_text(ui.sym_result, &wn);
        }
        save_settings(ui);
    }

    /// "Set symbol": ask the server, as the logged-in account, for the symbol. The server's answer (also "not
    /// allowed on this server") appears under the button and in the log.
    fn on_set_symbol(ui: &mut Ui) {
        if ui.busy {
            return;
        }
        let say = |ui: &Ui, s: &str| {
            set_text(ui.sym_result, s);
            append_log(ui.log, &format!("Set symbol: {s}"));
        };
        let server = match server_of(ui) {
            Ok(s) => s,
            Err(e) => return say(ui, &format!("Server: {e}")),
        };
        let sym = get_text(ui.symbol).trim().to_string();
        match symbol::check(&sym) {
            SymbolCheck::Empty => return say(ui, "Enter the symbol first."),
            SymbolCheck::Warning(wn) => return say(ui, &wn),
            SymbolCheck::Ok => {}
        }
        if !ui.logged_in {
            return say(ui, "Log in first.");
        }
        save_settings(ui);
        set_text(ui.sym_result, &format!("Asking {}...", server.http_authority()));
        append_log(ui.log, &format!("--- Set symbol {sym} on {}", server.http_authority()));
        start_job(ui, symbol_job(server, sym));
    }

    fn on_access_denied(ui: &mut Ui, p: &Path) {
        append_log(ui.log, &format!("ERROR: access denied writing {}", p.display()));
        if install::is_wine() {
            append_log(ui.log, "Under Wine: make the game folder writable for your user (no elevation exists there).");
            return;
        }
        let text = format!(
            "Windows denied access to:\n{}\n\nSetting up the game folder needs administrator rights (once per server). Restart Deermuda-Client-Launcher as administrator?",
            p.display()
        );
        if message_box(ui.hwnd, &text, MB_YESNO | MB_ICONWARNING) == IDYES {
            save_settings(ui);
            if let Ok(exe) = std::env::current_exe() {
                let r = unsafe { ShellExecuteW(ui.hwnd, w("runas").as_ptr(), w(&exe.display().to_string()).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
                if r as usize > 32 {
                    unsafe {
                        DestroyWindow(ui.hwnd);
                    }
                } else {
                    append_log(ui.log, "Elevation was cancelled or failed.");
                }
            }
        }
    }

    fn show_login(ui: &mut Ui, l: Option<&Login>) {
        ui.logged_in = l.is_some();
        match l {
            Some(l) => set_text(ui.login_state, &format!("Logged in as {} (symbol {}). Press Play.", l.name, if l.symbol.is_empty() { "?" } else { &l.symbol })),
            None => set_text(ui.login_state, "Not logged in."),
        }
        let busy = ui.busy;
        set_busy(ui, busy);
    }

    fn drain_queue() {
        // While a handler holds the UI state (e.g. a message box's modal loop), leave the messages queued; the
        // window procedure re-posts WM_APP_WORK when the handler returns.
        if !UI.with(|u| u.try_borrow_mut().is_ok()) {
            return;
        }
        let msgs: Vec<Msg> = QUEUE.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        for m in msgs {
            with_ui(|ui| match m {
                Msg::Log(s) => append_log(ui.log, &s),
                Msg::Status { summary, warnings } => {
                    set_text(ui.status, &format!("Game: {summary}"));
                    for wn in warnings {
                        append_log(ui.log, &format!("warning: {wn}"));
                    }
                }
                Msg::Refs(n) => set_text(ui.refs, &if n == usize::MAX { String::new() } else { format!("Original hosts the game still uses: {n}") }),
                Msg::Originals(s) => set_text(ui.originals, &s),
                Msg::AccessDenied(p) => on_access_denied(ui, &p),
                Msg::LoginState(l) => show_login(ui, l.as_ref()),
                Msg::ClearPassword => set_text(ui.password, ""),
                Msg::TrustAsk { server, fingerprint, retry } => {
                    let text = format!(
                        "This is the first time this launcher connects to {}. The server identifies itself with this key:\n\n{fingerprint}\n\nIf the server's operator published a fingerprint (on their website or Discord, for example), check that it is exactly the same. Trust this server?\n\nThe launcher remembers the key and refuses any other one for this server, so nobody can pretend to be it later.",
                        server.http_authority()
                    );
                    if message_box(ui.hwnd, &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
                        match trust::set(&server, &fingerprint) {
                            Ok(()) => {
                                append_log(ui.log, &format!("Trusted {} ({fingerprint}).", server.http_authority()));
                                ui.queued = Some(retry);
                            }
                            Err(e) => append_log(ui.log, &format!("ERROR: can't save the trusted key: {e}")),
                        }
                    } else {
                        append_log(ui.log, "Not trusted: nothing was sent to the server.");
                    }
                }
                Msg::KeyChanged { server, trusted, seen, retry } => {
                    append_log(ui.log, &format!("WARNING: the key of {} has changed (trusted {trusted}, now {seen}). Nothing was sent.", server.http_authority()));
                    let text = format!(
                        "WARNING: the server {} now identifies itself with a different key.\n\nTrusted: {trusted}\nNow:     {seen}\n\nThis happens when the operator made a new key (for example after moving the server), but it is also what it looks like when someone pretends to be the server to catch your password. Nothing was sent.\n\nOnly trust the new key if the server's operator told you they changed it and published this fingerprint. Trust the new key?",
                        server.http_authority()
                    );
                    if message_box(ui.hwnd, &text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES {
                        match trust::set(&server, &seen) {
                            Ok(()) => {
                                append_log(ui.log, &format!("Trusted the new key of {} ({seen}).", server.http_authority()));
                                ui.queued = Some(retry);
                            }
                            Err(e) => append_log(ui.log, &format!("ERROR: can't save the trusted key: {e}")),
                        }
                    }
                }
                Msg::SymbolResult(r) => {
                    let (shown, logged) = match &r {
                        Ok(m) => (m.clone(), format!("Set symbol: server says: {m}")),
                        Err(e) => (format!("Not set: {e}"), format!("Set symbol: not set: {e}")),
                    };
                    set_text(ui.sym_result, &shown);
                    append_log(ui.log, &logged);
                }
                Msg::SetResult(r) => {
                    let (shown, logged) = match &r {
                        Ok(m) => (m.clone(), format!("Use set: server says: {m}")),
                        Err(e) => (format!("Not set: {e}"), format!("Use set: not set: {e}")),
                    };
                    set_text(ui.set_result, &shown);
                    append_log(ui.log, &logged);
                }
                Msg::Playing(p) => {
                    ui.playing = p;
                    set_text(ui.play, if p { "Playing..." } else { "Play" });
                }
                Msg::Done => {
                    set_busy(ui, false);
                    if let Some(r) = ui.queued.take() {
                        run_retry(ui, r);
                    }
                }
            });
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = (wp & 0xffff) as u16;
                let code = ((wp >> 16) & 0xffff) as u32;
                if code == EN_SETFOCUS || code == EN_KILLFOCUS {
                    refresh_field(hwnd, lp as HWND);
                }
                with_ui(|ui| match (id, code) {
                    (ID_PLAY, BN_CLICKED) => on_play(ui),
                    (ID_LOGIN, BN_CLICKED) => on_login(ui),
                    (ID_LOGOUT, BN_CLICKED) => on_logout(ui),
                    (ID_RESTORE, BN_CLICKED) => on_restore(ui),
                    (ID_VERIFY, BN_CLICKED) => on_verify(ui),
                    (ID_BROWSE, BN_CLICKED) => on_browse(ui),
                    (ID_FOLDER, BN_CLICKED) => on_folder(ui),
                    (ID_SERVER, EN_CHANGE) => {
                        let busy = ui.busy;
                        set_busy(ui, busy);
                    }
                    (ID_SERVER, EN_KILLFOCUS) => {
                        if !ui.busy {
                            save_settings(ui);
                            refresh(ui);
                        }
                    }
                    (ID_SYMBOL, EN_KILLFOCUS) => on_symbol_changed(ui),
                    (ID_ACCOUNT, EN_KILLFOCUS) => save_settings(ui),
                    (ID_SETSYM, BN_CLICKED) => on_set_symbol(ui),
                    (ID_SETBROWSE, BN_CLICKED) => on_set_browse(ui),
                    (ID_SETFILE, EN_KILLFOCUS) => on_set_file_changed(ui),
                    (ID_USESET, BN_CLICKED) => on_use_set(ui),
                    (i, CBN_SELCHANGE) if (ID_LAYER..ID_LAYER + 4).contains(&i) => on_layer_changed(ui),
                    (ID_INSTALL, EN_KILLFOCUS) => {
                        let p = install_path(ui);
                        if !ui.busy && install::is_valid_install(&p) {
                            save_settings(ui);
                            refresh(ui);
                        }
                    }
                    _ => {}
                });
                if QUEUE.lock().map(|q| !q.is_empty()).unwrap_or(false) {
                    PostMessageW(hwnd, WM_APP_WORK, 0, 0);
                }
                0
            }
            WM_APP_WORK => {
                drain_queue();
                0
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX_ => {
                let Some(l) = look() else { return DefWindowProcW(hwnd, msg, wp, lp) };
                let (hdc, ctl, p) = (wp as HDC, lp as usize, &l.pal);
                // Text fields, the open drop-down lists and the (read-only) log; labels, with explanations in the
                // secondary colour.
                let (fg, bg, brush) = if msg == WM_CTLCOLORLISTBOX_ {
                    (p.field_text, p.field, l.field)
                } else if msg == WM_CTLCOLOREDIT || ctl == LOG_HWND.with(|c| c.get()) {
                    if msg == WM_CTLCOLOREDIT && GetFocus() as usize == ctl {
                        (p.field_text, p.field_focused, l.field_focused)
                    } else {
                        (p.field_text, p.field, l.field)
                    }
                } else if HINTS.with(|h| h.borrow().contains(&ctl)) {
                    (p.text_secondary, p.window, l.window)
                } else {
                    (p.text, p.window, l.window)
                };
                SetTextColor(hdc, fg.colorref());
                SetBkColor(hdc, bg.colorref());
                brush as LRESULT
            }
            WM_NOTIFY => {
                let hdr = &*(lp as *const NMHDR);
                if hdr.code == NM_CUSTOMDRAW {
                    if let (Some(l), Some(kind)) = (look(), painted_kind(hdr.hwndFrom)) {
                        // High contrast: Windows draws the buttons in the user's system colours.
                        if !l.pal.high_contrast {
                            let cd = &*(lp as *const NMCUSTOMDRAW);
                            if cd.dwDrawStage == CDDS_PREPAINT {
                                paint_button(hdr.hwndFrom, kind, cd, &l.pal);
                                return CDRF_SKIPDEFAULT;
                            }
                            return CDRF_DODEFAULT;
                        }
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DRAWITEM => {
                let di = &*(lp as *const DRAWITEMSTRUCT);
                match look() {
                    Some(l) if di.hwndItem as usize == HELP.with(|c| c.get()) => {
                        paint_help(di, &l.pal);
                        1
                    }
                    _ => DefWindowProcW(hwnd, msg, wp, lp),
                }
            }
            WM_ERASEBKGND => match look() {
                Some(l) => {
                    let mut r: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut r);
                    FillRect(wp as HDC, &r, l.window);
                    1
                }
                None => DefWindowProcW(hwnd, msg, wp, lp),
            },
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if let Some(l) = look() {
                    let focus = GetFocus() as usize;
                    FIELDS.with(|f| {
                        for fl in f.borrow().iter() {
                            paint_field(hdc, fl, fl.edit == focus, &l.pal);
                        }
                    });
                }
                EndPaint(hwnd, &ps);
                0
            }
            WM_LBUTTONDOWN => {
                // A click on a field's padding puts the cursor in the field.
                let (x, y) = ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
                let hit = FIELDS.with(|f| f.borrow().iter().find(|fl| x >= fl.frame.left && x < fl.frame.right && y >= fl.frame.top && y < fl.frame.bottom).map(|fl| fl.edit));
                if let Some(e) = hit {
                    SetFocus(e as HWND);
                }
                0
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED_ => {
                // The user switched dark/light mode, the accent colour or high contrast: follow now, and once more
                // shortly after, in case Windows hadn't finished writing the new colours.
                apply_theme(hwnd);
                SetTimer(hwnd, THEME_TIMER, 700, None);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_TIMER if wp == THEME_TIMER => {
                KillTimer(hwnd, THEME_TIMER);
                apply_theme(hwnd);
                0
            }
            WM_CLOSE => {
                let close = with_ui(|ui| {
                    if ui.playing {
                        let q = "The game is running. It logs in and saves your spells through this launcher: closing it now cuts the game off from the server.\n\nClose the launcher anyway?";
                        message_box(ui.hwnd, q, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
                    } else if ui.busy {
                        append_log(ui.log, "Busy - please wait until the current operation finishes.");
                        false
                    } else {
                        save_settings(ui);
                        true
                    }
                })
                .unwrap_or(false);
                if close {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    /// A standard tooltip showing `text` while the mouse rests on any of `tools` (wrapped, shown for 30 s).
    unsafe fn add_tooltip(owner: HWND, hinst: HINSTANCE, tools: &[HWND], text: &str, scale: f32) {
        use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX, TTTOOLINFOW};
        let icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_WIN95_CLASSES };
        InitCommonControlsEx(&icc);
        let tip = CreateWindowExW(
            WS_EX_TOPMOST,
            w("tooltips_class32").as_ptr(),
            std::ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            owner,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if tip.is_null() {
            return;
        }
        TIP.with(|c| c.set(tip as usize));
        // The launcher breaks the lines itself (Windows versions disagree on whether the maximum width is scaled for
        // the display): with the window's font, which is the tooltip's too. The maximum width leaves room for small
        // differences, so the tooltip doesn't break the lines again.
        let max = (TIP_WIDTH as f32 * scale).round() as i32;
        let dc = GetDC(owner);
        let old = SelectObject(dc, FONT.with(|f| f.get()) as HGDIOBJ);
        let wrapped = deermuda_launcher::wrap::wrap(text, max, |s| {
            let ws: Vec<u16> = s.encode_utf16().collect();
            let mut size = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, ws.as_ptr(), ws.len() as i32, &mut size);
            size.cx
        });
        SelectObject(dc, old);
        ReleaseDC(owner, dc);
        SendMessageW(tip, TTM_SETMAXTIPWIDTH, 0, (max + max / 3) as LPARAM);
        SendMessageW(tip, TTM_SETDELAYTIME, TTDT_AUTOPOP, 30_000);
        SendMessageW(tip, TTM_SETDELAYTIME, TTDT_INITIAL, 150);
        let mut wide = w(&wrapped);
        for &t in tools {
            let mut ti: TTTOOLINFOW = std::mem::zeroed();
            ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
            ti.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
            ti.hwnd = owner;
            ti.uId = t as usize;
            ti.hinst = hinst;
            ti.lpszText = wide.as_mut_ptr();
            // the tooltip keeps its own copy of the text
            SendMessageW(tip, TTM_ADDTOOLW, 0, &ti as *const _ as LPARAM);
        }
    }

    unsafe fn child(parent: HWND, class: &str, text: &str, style: u32, ex: u32, x: i32, y: i32, cx: i32, cy: i32, id: u16, font: HFONT, scale: f32) -> HWND {
        let s = |v: i32| (v as f32 * scale).round() as i32;
        let h = CreateWindowExW(ex, w(class).as_ptr(), w(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, s(x), s(y), s(cx), s(cy), parent, id as usize as HMENU, GetModuleHandleW(std::ptr::null()), std::ptr::null());
        SendMessageW(h, WM_SETFONT, font as WPARAM, 1);
        h
    }

    pub fn run() {
        unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            let hinst = GetModuleHandleW(std::ptr::null());
            let class = w("deermuda-client-launcher-main");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: LoadIconW(std::ptr::null_mut(), IDI_APPLICATION),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                // painted in WM_ERASEBKGND with the theme's colour
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            RegisterClassExW(&wc);

            // System DPI (the manifest declares dpiAware) and the system message font.
            let dc = GetDC(std::ptr::null_mut());
            let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32);
            ReleaseDC(std::ptr::null_mut(), dc);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
            ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
            let font = if SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut c_void, 0) != 0 {
                CreateFontIndirectW(&ncm.lfMessageFont)
            } else {
                GetStockObject(DEFAULT_GUI_FONT) as HFONT
            };

            let (cw, ch) = (560, 693);
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
            let mut r = RECT { left: 0, top: 0, right: (cw as f32 * scale) as i32, bottom: (ch as f32 * scale) as i32 };
            AdjustWindowRectEx(&mut r, style, 0, 0);
            let title = format!("Deermuda-Client-Launcher {}", env!("CARGO_PKG_VERSION"));
            let hwnd = CreateWindowExW(0, class.as_ptr(), w(&title).as_ptr(), style, CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null());
            MAIN_HWND = hwnd as usize;
            SCALE.with(|c| c.set(scale));
            FONT.with(|c| c.set(font as usize));
            let text_h = {
                let dc = GetDC(hwnd);
                let old = SelectObject(dc, font as HGDIOBJ);
                let mut tm: TEXTMETRICW = std::mem::zeroed();
                GetTextMetricsW(dc, &mut tm);
                SelectObject(dc, old);
                ReleaseDC(hwnd, dc);
                tm.tmHeight.max(1)
            };

            let st = SS_LEFT;
            let ed = WS_TABSTOP | ES_AUTOHSCROLL;
            let bt = WS_TABSTOP | BS_PUSHBUTTON;
            let c = |class: &str, text: &str, style: u32, x: i32, y: i32, cx: i32, cy: i32, id: u16| child(hwnd, class, text, style, 0, x, y, cx, cy, id, font, scale);
            // explanations next to the controls, in the theme's secondary text colour
            let hint = |text: &str, x: i32, y: i32, cx: i32, cy: i32| {
                let h = c("STATIC", text, st, x, y, cx, cy, 0);
                HINTS.with(|v| v.borrow_mut().push(h as usize));
            };
            let fld = |style: u32, x: i32, y: i32, cx: i32, cy: i32, id: u16| field(hwnd, style, x, y, cx, cy, id, font, text_h);
            let button = |text: &str, style: u32, x: i32, y: i32, cx: i32, cy: i32, id: u16, kind: Painted| {
                let h = c("BUTTON", text, style, x, y, cx, cy, id);
                PAINTED.with(|v| v.borrow_mut().push((h as usize, kind)));
                h
            };
            let plain = Painted::Button;

            c("STATIC", "Game folder:", st, 12, 15, 90, 18, 0);
            let install_e = fld(ed, 105, 11, 350, 25, ID_INSTALL);
            let browse = button("Browse...", bt, 462, 11, 86, 25, ID_BROWSE, plain);

            c("STATIC", "Server:", st, 12, 50, 90, 18, 0);
            let server_e = fld(ed, 105, 46, 230, 25, ID_SERVER);
            hint("Host name or IP address. Add :port only if the server's operator gives one.", 342, 44, 206, 32);

            c("STATIC", "Account:", st, 12, 87, 90, 18, 0);
            let account_e = fld(ed, 105, 83, 140, 25, ID_ACCOUNT);
            c("STATIC", "Password:", st, 255, 87, 62, 18, 0);
            let password_e = fld(ed | ES_PASSWORD, 318, 83, 128, 25, ID_PASSWORD);
            let login_b = button("Log in", bt, 452, 83, 96, 25, ID_LOGIN, plain);
            let login_state = c("STATIC", "Not logged in.", st | SS_ENDELLIPSIS, 105, 114, 340, 18, ID_LOGINSTATE);
            let logout_b = button("Log out", bt, 452, 111, 96, 24, ID_LOGOUT, plain);
            let fawn_cb = button("Start as fawn (new accounts only)", WS_TABSTOP | BS_AUTOCHECKBOX, 105, 136, 232, 20, ID_FAWN, Painted::Check);
            let fawn_help = c("STATIC", "?", SS_OWNERDRAW | SS_NOTIFY, 340, 137, 18, 18, ID_FAWNHELP);
            HELP.with(|c| c.set(fawn_help as usize));
            hint("The password goes to the server encrypted, once. The launcher keeps a login token, never the password.", 105, 160, 443, 32);

            let play_b = button("Play", WS_TABSTOP | BS_DEFPUSHBUTTON, 105, 196, 180, 34, ID_PLAY, Painted::Primary);
            hint("Sets up the game for the server (once), then starts it logged in.", 295, 196, 253, 34);

            c("STATIC", "Symbol:", st, 12, 246, 90, 18, 0);
            let symbol_e = fld(ed, 105, 242, 60, 25, ID_SYMBOL);
            let setsym = button("Set symbol", bt, 172, 242, 96, 25, ID_SETSYM, plain);
            hint("4 characters, e.g. AQet (2AQet: glyph set 2).", 276, 246, 272, 18);
            let sym_result = c("STATIC", "", st, 105, 271, 443, 32, ID_SYMRESULT);

            // the set: a set file on this PC, one spell per list, and the server's answer
            c("STATIC", "Set file:", st, 12, 315, 90, 18, 0);
            let set_file_e = fld(ed, 105, 311, 236, 25, ID_SETFILE);
            let set_browse = button("Choose file...", bt, 347, 311, 96, 25, ID_SETBROWSE, plain);
            let use_set = button("Use set", bt, 449, 311, 99, 25, ID_USESET, plain);
            let mut layers = [std::ptr::null_mut(); 4];
            for (i, label) in ["Antlers", "Mask", "Pelt", "Shapeshift"].iter().enumerate() {
                let x = 105 + i as i32 * 112;
                hint(label, x, 341, 106, 16);
                // the height includes the open list
                layers[i] = c("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, x, 358, 106, 240, ID_LAYER + i as u16);
                SendMessageW(layers[i], CB_SETMINVISIBLE, 12, 0);
                COMBOS.with(|v| v.borrow_mut().push(layers[i] as usize));
            }
            let set_result = c("STATIC", SET_HINT, st, 105, 388, 443, 32, ID_SETRESULT);

            let status = c("STATIC", "Game: reading the game files...", st | SS_PATHELLIPSIS, 12, 430, 430, 18, 0);
            let restore = button("Restore default", bt, 446, 426, 102, 25, ID_RESTORE, plain);
            let refs = c("STATIC", "", st, 12, 452, 330, 18, 0);
            let folder = button("Source folder...", bt, 342, 455, 98, 24, ID_FOLDER, plain);
            let verify = button("Verify", bt, 446, 455, 102, 24, ID_VERIFY, plain);
            let originals = c("STATIC", "Originals: ...", st | SS_ENDELLIPSIS, 12, 474, 330, 18, 0);

            let log = fld(WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, 12, 499, 536, 182, ID_LOG);
            LOG_HWND.with(|c| c.set(log as usize));

            // The "?" (and the checkbox itself) explain "Start as fawn" in a tooltip.
            add_tooltip(hwnd, hinst, &[fawn_help, fawn_cb], FAWN_HELP, scale);
            // Dark or light like Windows, with the user's accent colour (before the window shows: no white flash).
            apply_theme(hwnd);

            SendMessageW(symbol_e, EM_SETLIMITTEXT, 5, 0);
            SendMessageW(account_e, EM_SETLIMITTEXT, 64, 0);
            SendMessageW(password_e, EM_SETLIMITTEXT, 128, 0);
            SendMessageW(server_e, EM_SETLIMITTEXT, 200, 0);
            SendMessageW(set_file_e, EM_SETLIMITTEXT, 1000, 0);

            // Pre-fill: settings first, then detection.
            let s = Settings::load();
            let (inst, how) = if !s.install.is_empty() && install::is_valid_install(Path::new(&s.install)) {
                (PathBuf::from(&s.install), "last used")
            } else if let Some((p, how)) = install::detect() {
                (p, how)
            } else {
                (PathBuf::from(install::DEFAULT_INSTALL), "not found - use Browse")
            };
            set_text(install_e, &inst.display().to_string());
            set_text(server_e, &s.server);
            set_text(symbol_e, &s.symbol);
            set_text(account_e, &s.account);
            set_text(set_file_e, &s.set_file);
            SendMessageW(fawn_cb, BM_SETCHECK, if s.start_as_fawn { 1 } else { 0 }, 0);
            let source_folder = (!s.source_folder.is_empty()).then(|| PathBuf::from(&s.source_folder));

            let mut ui = Ui {
                hwnd,
                install: install_e,
                server: server_e,
                originals,
                symbol: symbol_e,
                account: account_e,
                password: password_e,
                fawn: fawn_cb,
                login_state,
                sym_result,
                set_file: set_file_e,
                layers,
                set_result,
                set: None,
                status,
                refs,
                log,
                play: play_b,
                logout: logout_b,
                buttons: [browse, restore, folder, verify, setsym, login_b, fawn_cb, set_browse, use_set].into_iter().chain(layers).collect(),
                source_folder,
                busy: false,
                playing: false,
                logged_in: false,
                queued: None,
            };
            append_log(log, &format!("Deermuda-Client-Launcher {} - game folder: {} ({how})", env!("CARGO_PKG_VERSION"), inst.display()));
            if install::is_wine() {
                append_log(log, "Running under Wine.");
            }
            // the set file chosen last: its lists again (only read)
            if !s.set_file.trim().is_empty() {
                load_set_file(&mut ui, Path::new(s.set_file.trim()), true);
            }
            refresh(&mut ui);
            UI.with(|u| *u.borrow_mut() = Some(ui));

            ShowWindow(hwnd, SW_SHOWNORMAL);
            UpdateWindow(hwnd);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if IsDialogMessageW(hwnd, &msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let _ = MB_OK;
        }
    }
}

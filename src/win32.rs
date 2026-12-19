#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use crate::detector::Frame;

pub type HWND = *mut c_void;
pub type HDC = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HFONT = *mut c_void;
pub type HMENU = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type BOOL = i32;
pub type DWORD = u32;
pub type UINT = u32;
pub type WORD = u16;
pub type LONG = i32;
pub type ATOM = u16;
pub type SHORT = i16;
pub type BYTE = u8;

pub const FALSE: BOOL = 0;
pub const TRUE: BOOL = 1;

pub const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub const WS_CAPTION: DWORD = 0x00C0_0000;
pub const WS_SYSMENU: DWORD = 0x0008_0000;
pub const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
pub const WS_CHILD: DWORD = 0x4000_0000;
pub const WS_VISIBLE: DWORD = 0x1000_0000;
pub const WS_TABSTOP: DWORD = 0x0001_0000;
pub const WS_VSCROLL: DWORD = 0x0020_0000;
pub const WS_BORDER: DWORD = 0x0080_0000;
pub const WS_GROUP: DWORD = 0x0002_0000;

pub const WS_EX_CLIENTEDGE: DWORD = 0x0000_0200;

pub const BS_PUSHBUTTON: DWORD = 0x0000_0000;
pub const BS_DEFPUSHBUTTON: DWORD = 0x0000_0001;
pub const BS_AUTOCHECKBOX: DWORD = 0x0000_0003;
pub const BS_AUTORADIOBUTTON: DWORD = 0x0000_0009;
pub const BS_GROUPBOX: DWORD = 0x0000_0007;
pub const BST_UNCHECKED: usize = 0;
pub const BST_CHECKED: usize = 1;

pub const SS_LEFT: DWORD = 0x0000_0000;

pub const CBS_DROPDOWNLIST: DWORD = 0x0003;
pub const CBS_HASSTRINGS: DWORD = 0x0200;

pub const ES_CENTER: DWORD = 0x0001;
pub const ES_MULTILINE: DWORD = 0x0004;
pub const ES_AUTOVSCROLL: DWORD = 0x0040;
pub const ES_READONLY: DWORD = 0x0800;
pub const ES_NUMBER: DWORD = 0x2000;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;
pub const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;

pub const WM_DESTROY: UINT = 0x0002;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_SETFONT: UINT = 0x0030;
pub const WM_CTLCOLORSTATIC: UINT = 0x0138;
pub const WM_ACTIVATE: UINT = 0x0006;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_NOTIFY: UINT = 0x004E;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_HOTKEY: UINT = 0x0312;
pub const WM_APP: UINT = 0x8000;
pub const WM_DPICHANGED: UINT = 0x02E0;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_SETTEXT: UINT = 0x000C;

pub const BM_GETCHECK: UINT = 0x00F0;
pub const BM_SETCHECK: UINT = 0x00F1;

pub const CB_ADDSTRING: UINT = 0x0143;
pub const CB_RESETCONTENT: UINT = 0x014B;
pub const CB_GETCURSEL: UINT = 0x0147;
pub const CB_SETCURSEL: UINT = 0x014E;
pub const CBN_SELCHANGE: u16 = 1;

pub const EN_KILLFOCUS: u16 = 0x0200;
pub const EN_CHANGE: u16 = 0x0300;

pub const TCIF_TEXT: UINT = 0x0001;
pub const TCM_GETCURSEL: UINT = 0x130B;
pub const TCM_SETCURSEL: UINT = 0x130C;
pub const TCM_INSERTITEMW: UINT = 0x133E;
pub const TCN_SELCHANGE: UINT = -551i32 as u32;

pub const ES_AUTOHSCROLL: DWORD = 0x0080;

pub const EM_SETSEL: UINT = 0x00B1;
pub const EM_REPLACESEL: UINT = 0x00C2;
pub const EM_SCROLLCARET: UINT = 0x00B7;
pub const EM_LIMITTEXT: UINT = 0x00C5;

pub const WA_ACTIVE: WPARAM = 1;
pub const MK_LBUTTON: WPARAM = 0x0001;

pub const COLOR_WINDOW: usize = 5;
pub const COLOR_BTNFACE: usize = 15;
pub const TRANSPARENT: i32 = 1;

pub const IDC_ARROW: usize = 32512;
pub const IDI_APPLICATION: usize = 32512;
pub const CS_HREDRAW: UINT = 0x0002;
pub const CS_VREDRAW: UINT = 0x0001;

pub const ICC_STANDARD_CLASSES: DWORD = 0x0000_4000;
pub const ICC_TAB_CLASSES: DWORD = 0x0000_0008;

pub const PW_CLIENTONLY: UINT = 0x0000_0001;
pub const PW_RENDERFULLCONTENT: UINT = 0x0000_0002;
pub const PW_RENDERFULLCONTENT_CLIENT: UINT = PW_CLIENTONLY | PW_RENDERFULLCONTENT;

pub const DIB_RGB_COLORS: UINT = 0;

pub const INPUT_MOUSE: DWORD = 0;
pub const MOUSEEVENTF_MOVE: DWORD = 0x0001;
pub const MOUSEEVENTF_LEFTDOWN: DWORD = 0x0002;
pub const MOUSEEVENTF_LEFTUP: DWORD = 0x0004;
pub const MOUSEEVENTF_VIRTUALDESK: DWORD = 0x4000;
pub const MOUSEEVENTF_ABSOLUTE: DWORD = 0x8000;

pub const SM_XVIRTUALSCREEN: i32 = 76;
pub const SM_YVIRTUALSCREEN: i32 = 77;
pub const SM_CXVIRTUALSCREEN: i32 = 78;
pub const SM_CYVIRTUALSCREEN: i32 = 79;

pub const VK_LBUTTON: i32 = 0x01;
pub const VK_RBUTTON: i32 = 0x02;
pub const VK_MBUTTON: i32 = 0x04;
pub const VK_XBUTTON1: i32 = 0x05;
pub const VK_XBUTTON2: i32 = 0x06;
pub const VK_MENU: u8 = 0x12;
pub const VK_F8: UINT = 0x77;
pub const VK_F9: UINT = 0x78;
pub const KEYEVENTF_KEYUP: DWORD = 0x0002;

pub const GW_HWNDPREV: UINT = 3;
pub const HWND_BOTTOM: HWND = 1isize as HWND;
pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOACTIVATE: UINT = 0x0010;

pub const GA_ROOT: UINT = 2;

pub const ES_CONTINUOUS: DWORD = 0x8000_0000;
pub const ES_SYSTEM_REQUIRED: DWORD = 0x0000_0001;
pub const ES_DISPLAY_REQUIRED: DWORD = 0x0000_0002;

pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: *mut c_void = -4isize as *mut c_void;

pub const FW_NORMAL: i32 = 400;
pub const FW_SEMIBOLD: i32 = 600;
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: DWORD = 1;
pub const OUT_DEFAULT_PRECIS: DWORD = 0;
pub const CLIP_DEFAULT_PRECIS: DWORD = 0;
pub const CLEARTYPE_QUALITY: DWORD = 5;
pub const DEFAULT_PITCH: DWORD = 0;
pub const LOGPIXELSY: i32 = 90;

pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: DWORD,
    pub dwICC: DWORD,
}

#[repr(C)]
pub struct NMHDR {
    pub hwndFrom: HWND,
    pub idFrom: usize,
    pub code: UINT,
}

#[repr(C)]
pub struct TCITEMW {
    pub mask: UINT,
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub pszText: *mut u16,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: LPARAM,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RGBQUAD {
    pub rgbBlue: BYTE,
    pub rgbGreen: BYTE,
    pub rgbRed: BYTE,
    pub rgbReserved: BYTE,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [RGBQUAD; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOUSEINPUT {
    pub dx: LONG,
    pub dy: LONG,
    pub mouseData: DWORD,
    pub dwFlags: DWORD,
    pub time: DWORD,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union INPUT_UNION {
    pub mi: MOUSEINPUT,
    pub padding: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LASTINPUTINFO {
    pub cbSize: UINT,
    pub dwTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUITHREADINFO {
    pub cbSize: DWORD,
    pub flags: DWORD,
    pub hwndActive: HWND,
    pub hwndFocus: HWND,
    pub hwndCapture: HWND,
    pub hwndMenuOwner: HWND,
    pub hwndMoveSize: HWND,
    pub hwndCaret: HWND,
    pub rcCaret: RECT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INPUT {
    pub type_: DWORD,
    pub u: INPUT_UNION,
}

#[link(name = "user32")]
extern "system" {
    pub fn SetProcessDpiAwarenessContext(value: *mut c_void) -> BOOL;
    pub fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub fn AdjustWindowRectEx(
        lpRect: *mut RECT,
        dwStyle: DWORD,
        bMenu: BOOL,
        dwExStyle: DWORD,
    ) -> BOOL;
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn GetMessageW(
        lpMsg: *mut MSG,
        hWnd: HWND,
        wMsgFilterMin: UINT,
        wMsgFilterMax: UINT,
    ) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    pub fn EnableWindow(hWnd: HWND, bEnable: BOOL) -> BOOL;
    pub fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> BOOL;
    pub fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    pub fn GetWindowTextLengthW(hWnd: HWND) -> i32;
    pub fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    pub fn EnumWindows(
        lpEnumFunc: Option<unsafe extern "system" fn(HWND, LPARAM) -> BOOL>,
        lParam: LPARAM,
    ) -> BOOL;
    pub fn IsWindow(hWnd: HWND) -> BOOL;
    pub fn IsWindowVisible(hWnd: HWND) -> BOOL;
    pub fn IsIconic(hWnd: HWND) -> BOOL;
    pub fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut DWORD) -> DWORD;
    pub fn GetForegroundWindow() -> HWND;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn BringWindowToTop(hWnd: HWND) -> BOOL;
    pub fn AttachThreadInput(idAttach: DWORD, idAttachTo: DWORD, fAttach: BOOL) -> BOOL;
    pub fn GetWindow(hWnd: HWND, uCmd: UINT) -> HWND;
    pub fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    pub fn WindowFromPoint(Point: POINT) -> HWND;
    pub fn GetAncestor(hwnd: HWND, gaFlags: UINT) -> HWND;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn SetCursorPos(X: i32, Y: i32) -> BOOL;
    pub fn SendInput(cInputs: UINT, pInputs: *const INPUT, cbSize: i32) -> UINT;
    pub fn keybd_event(bVk: BYTE, bScan: BYTE, dwFlags: DWORD, dwExtraInfo: usize);
    pub fn GetAsyncKeyState(vKey: i32) -> SHORT;
    pub fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> BOOL;
    pub fn GetGUIThreadInfo(idThread: DWORD, pgui: *mut GUITHREADINFO) -> BOOL;
    pub fn PrintWindow(hwnd: HWND, hdcBlt: HDC, nFlags: UINT) -> BOOL;
    pub fn GetDC(hWnd: HWND) -> HDC;
    pub fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    pub fn RegisterHotKey(hWnd: HWND, id: i32, fsModifiers: UINT, vk: UINT) -> BOOL;
    pub fn UnregisterHotKey(hWnd: HWND, id: i32) -> BOOL;
    pub fn GetSysColor(nIndex: i32) -> DWORD;
    pub fn GetSysColorBrush(nIndex: i32) -> HBRUSH;
    pub fn MessageBoxW(
        hWnd: HWND,
        lpText: *const u16,
        lpCaption: *const u16,
        uType: UINT,
    ) -> i32;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: UINT,
        cLines: UINT,
        lpvBits: *mut c_void,
        lpbmi: *mut BITMAPINFO,
        usage: UINT,
    ) -> i32;
    pub fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const u16,
    ) -> HFONT;
    pub fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    pub fn GetCurrentThreadId() -> DWORD;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn GetTickCount() -> DWORD;
    pub fn SetThreadExecutionState(esFlags: DWORD) -> DWORD;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL;
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn init_common_controls() {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as DWORD,
            dwICC: ICC_STANDARD_CLASSES | ICC_TAB_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);
    }
}

pub fn set_prevent_sleep(enable: bool) {
    unsafe {
        if enable {
            let _ = SetThreadExecutionState(
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
            );
        } else {
            let _ = SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

pub fn get_system_dpi() -> i32 {
    unsafe {
        let hdc = GetDC(null_mut());
        if hdc.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSY);
        ReleaseDC(null_mut(), hdc);
        if dpi > 0 { dpi } else { 96 }
    }
}

pub fn create_ui_font(point_size: i32, weight: i32, dpi: i32) -> HFONT {
    let height = -((point_size * dpi) / 72);
    let face = to_wide("Yu Gothic UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            face.as_ptr(),
        )
    }
}

pub fn make_lparam(low: i32, high: i32) -> LPARAM {
    (((high as u32 & 0xFFFF) << 16) | (low as u32 & 0xFFFF)) as isize
}

pub fn loword_usize(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

pub fn hiword_usize(v: usize) -> u16 {
    ((v >> 16) & 0xFFFF) as u16
}

#[derive(Clone, Copy, Debug)]
pub struct WindowInfo {
    pub hwnd: HWND,
    pub is_iconic: bool,
    pub is_foreground: bool,
    pub client_w: i32,
    pub client_h: i32,
}

unsafe impl Send for WindowInfo {}
unsafe impl Sync for WindowInfo {}

struct EnumCtx {
    self_pid: DWORD,
    exact: Option<HWND>,
    partial: Option<HWND>,
}

unsafe extern "system" fn enum_md_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd) == FALSE {
        return TRUE;
    }

    let ctx = &mut *(lparam as *mut EnumCtx);
    let mut pid: DWORD = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == ctx.self_pid {
        return TRUE;
    }

    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return TRUE;
    }

    let mut class_buf = [0u16; 128];
    let clen = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
    if clen <= 0 {
        return TRUE;
    }
    let class_name = String::from_utf16_lossy(&class_buf[..clen as usize]);
    if class_name != "UnityWndClass" {
        return TRUE;
    }

    let mut title_buf = vec![0u16; (title_len + 1) as usize];
    let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
    if tlen <= 0 {
        return TRUE;
    }
    let title = String::from_utf16_lossy(&title_buf[..tlen as usize]);
    let lower = title.trim().to_ascii_lowercase();

    if lower == "masterduel" {
        ctx.exact = Some(hwnd);
        return FALSE;
    }
    if ctx.partial.is_none() && (lower.contains("masterduel") || lower.contains("master duel")) {
        ctx.partial = Some(hwnd);
    }
    TRUE
}

pub fn find_masterduel_window() -> Option<WindowInfo> {
    unsafe {
        let mut ctx = EnumCtx {
            self_pid: GetCurrentProcessId(),
            exact: None,
            partial: None,
        };
        EnumWindows(Some(enum_md_callback), &mut ctx as *mut EnumCtx as LPARAM);
        let hwnd = ctx.exact.or(ctx.partial)?;
        let is_iconic = IsIconic(hwnd) != FALSE;
        let is_foreground = GetForegroundWindow() == hwnd;
        let mut rc = RECT::default();
        let (cw, ch) = if !is_iconic && GetClientRect(hwnd, &mut rc) != FALSE {
            (rc.right - rc.left, rc.bottom - rc.top)
        } else {
            (0, 0)
        };
        Some(WindowInfo {
            hwnd,
            is_iconic,
            is_foreground,
            client_w: cw,
            client_h: ch,
        })
    }
}

pub struct CapturedFrame {
    pub frame: Frame,
    pub origin_x: i32,
    pub origin_y: i32,
}

struct WindowDcGuard {
    hwnd: HWND,
    hdc: HDC,
}
impl Drop for WindowDcGuard {
    fn drop(&mut self) {
        if !self.hdc.is_null() {
            unsafe { ReleaseDC(self.hwnd, self.hdc) };
        }
    }
}

struct MemDcGuard(HDC);
impl Drop for MemDcGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DeleteDC(self.0) };
        }
    }
}

struct BitmapGuard {
    hdc: HDC,
    old_obj: HGDIOBJ,
    hbmp: HBITMAP,
}
impl Drop for BitmapGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.old_obj.is_null() && !self.hdc.is_null() {
                SelectObject(self.hdc, self.old_obj);
            }
            if !self.hbmp.is_null() {
                DeleteObject(self.hbmp);
            }
        }
    }
}

pub fn capture_window_bgra(hwnd: HWND) -> Option<CapturedFrame> {
    if hwnd.is_null() {
        return None;
    }
    unsafe {
        if IsWindow(hwnd) == FALSE || IsIconic(hwnd) != FALSE {
            return None;
        }
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc) == FALSE {
            return None;
        }
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;
        if cw < 100 || ch < 100 {
            return None;
        }

        let mut origin = POINT::default();
        if ClientToScreen(hwnd, &mut origin) == FALSE {
            return None;
        }

        let hdc_win = GetDC(hwnd);
        if hdc_win.is_null() {
            return None;
        }
        let _win_dc_guard = WindowDcGuard { hwnd, hdc: hdc_win };

        let hdc_mem = CreateCompatibleDC(hdc_win);
        if hdc_mem.is_null() {
            return None;
        }
        let _mem_dc_guard = MemDcGuard(hdc_mem);

        let hbmp = CreateCompatibleBitmap(hdc_win, cw, ch);
        if hbmp.is_null() {
            return None;
        }
        let old_obj = SelectObject(hdc_mem, hbmp);
        let _bmp_guard = BitmapGuard {
            hdc: hdc_mem,
            old_obj,
            hbmp,
        };

        let ok = PrintWindow(hwnd, hdc_mem, PW_RENDERFULLCONTENT_CLIENT);
        if ok == FALSE {
            return None;
        }

        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as DWORD;
        bmi.bmiHeader.biWidth = cw;
        bmi.bmiHeader.biHeight = -ch; // Top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = 0;

        let byte_len = (cw as usize).checked_mul(ch as usize)?.checked_mul(4)?;
        let mut bgra = vec![0u8; byte_len];
        let lines = GetDIBits(
            hdc_mem,
            hbmp,
            0,
            ch as UINT,
            bgra.as_mut_ptr() as *mut c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if lines != ch {
            return None;
        }

        Some(CapturedFrame {
            frame: Frame {
                width: cw as usize,
                height: ch as usize,
                bgra,
            },
            origin_x: origin.x,
            origin_y: origin.y,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickResult {
    Clicked,
    AbortedPointerBusy,
    AbortedFocusFailed,
    AbortedNotVisible,
    AbortedPreCheckFailed,
    AbortedCursorFailed,
}

pub fn get_last_input_tick() -> Option<u32> {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as UINT,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii) != FALSE {
            Some(lii.dwTime)
        } else {
            None
        }
    }
}

/// Returns true when the foreground window reports an active native text caret.
pub fn foreground_has_text_caret() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut pid: DWORD = 0;
        let tid = GetWindowThreadProcessId(fg, &mut pid);
        if tid == 0 {
            return false;
        }
        let mut gti: GUITHREADINFO = zeroed();
        gti.cbSize = size_of::<GUITHREADINFO>() as DWORD;
        if GetGUIThreadInfo(tid, &mut gti) == FALSE {
            return false;
        }
        !gti.hwndCaret.is_null()
            && (gti.rcCaret.right > gti.rcCaret.left || gti.rcCaret.bottom > gti.rcCaret.top)
    }
}

pub fn get_cursor_pos_point() -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt) != FALSE {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

pub fn any_pointer_button_down() -> bool {
    unsafe {
        [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
            .iter()
            .any(|&vk| (GetAsyncKeyState(vk) as u16 & 0x8000) != 0)
    }
}

fn send_mouse_event(dx: LONG, dy: LONG, dw_flags: DWORD) {
    unsafe {
        let mut inp: INPUT = zeroed();
        inp.type_ = INPUT_MOUSE;
        inp.u.mi = MOUSEINPUT {
            dx,
            dy,
            mouseData: 0,
            dwFlags: dw_flags,
            time: 0,
            dwExtraInfo: 0,
        };
        let _ = SendInput(1, &inp, size_of::<INPUT>() as i32);
    }
}

fn send_mouse_flag(dw_flags: DWORD) {
    send_mouse_event(0, 0, dw_flags);
}

/// Move cursor reliably across mixed-DPI multi-monitor setups (e.g. pen displays).
/// Returns false if a pen tablet driver or user keeps pulling the cursor away.
fn move_cursor_reliably(screen_x: i32, screen_y: i32) -> bool {
    unsafe {
        let _ = SetCursorPos(screen_x, screen_y);
    }
    thread::sleep(Duration::from_millis(15));
    if let Some((cx, cy)) = get_cursor_pos_point() {
        if (cx - screen_x).abs() <= 3 && (cy - screen_y).abs() <= 3 {
            return true;
        }
    }

    // Fallback for mixed-DPI monitor boundaries: virtual-desktop absolute SendInput + SetCursorPos
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
        let abs_x = (((screen_x - vx) as f64 * 65535.0) / (vw - 1).max(1) as f64)
            .round()
            .clamp(0.0, 65535.0) as LONG;
        let abs_y = (((screen_y - vy) as f64 * 65535.0) / (vh - 1).max(1) as f64)
            .round()
            .clamp(0.0, 65535.0) as LONG;
        send_mouse_event(
            abs_x,
            abs_y,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        );
        let _ = SetCursorPos(screen_x, screen_y);
    }
    thread::sleep(Duration::from_millis(20));
    match get_cursor_pos_point() {
        Some((cx, cy)) => (cx - screen_x).abs() <= 4 && (cy - screen_y).abs() <= 4,
        None => false,
    }
}

fn force_foreground(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_null() || IsWindow(hwnd) == FALSE {
            return false;
        }
        if GetForegroundWindow() == hwnd {
            return true;
        }
        let cur_tid = GetCurrentThreadId();
        let mut dummy_pid: DWORD = 0;
        let target_tid = GetWindowThreadProcessId(hwnd, &mut dummy_pid);

        for attempt in 0..3 {
            let fg = GetForegroundWindow();
            if fg == hwnd {
                return true;
            }
            let fg_tid = if !fg.is_null() {
                GetWindowThreadProcessId(fg, &mut dummy_pid)
            } else {
                0
            };

            let mut att_fg = false;
            let mut att_target = false;
            if fg_tid != 0 && fg_tid != cur_tid {
                att_fg = AttachThreadInput(cur_tid, fg_tid, TRUE) != FALSE;
            }
            if target_tid != 0 && target_tid != cur_tid && target_tid != fg_tid {
                att_target = AttachThreadInput(cur_tid, target_tid, TRUE) != FALSE;
            }

            if attempt >= 1 {
                // Standard Windows workaround to unlock foreground switching from background thread
                keybd_event(VK_MENU, 0, 0, 0);
                keybd_event(VK_MENU, 0, KEYEVENTF_KEYUP, 0);
            }

            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);

            if att_target {
                let _ = AttachThreadInput(cur_tid, target_tid, FALSE);
            }
            if att_fg {
                let _ = AttachThreadInput(cur_tid, fg_tid, FALSE);
            }

            thread::sleep(Duration::from_millis(65));
            if GetForegroundWindow() == hwnd {
                return true;
            }
        }
        GetForegroundWindow() == hwnd
    }
}

fn is_target_visible_at(screen_x: i32, screen_y: i32, expected_hwnd: HWND) -> bool {
    unsafe {
        let hit = WindowFromPoint(POINT {
            x: screen_x,
            y: screen_y,
        });
        if hit.is_null() {
            return false;
        }
        let root = GetAncestor(hit, GA_ROOT);
        root == expected_hwnd || hit == expected_hwnd
    }
}

fn restore_window_and_focus(
    hwnd: HWND,
    prev_fg: HWND,
    prev_z: HWND,
    was_occluded: bool,
    prev_cursor: POINT,
) {
    unsafe {
        let _ = SetCursorPos(prev_cursor.x, prev_cursor.y);
        if was_occluded && IsWindow(hwnd) != FALSE {
            let insert_after = if !prev_z.is_null() && IsWindow(prev_z) != FALSE && prev_z != hwnd {
                prev_z
            } else {
                HWND_BOTTOM
            };
            let _ = SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
            );
        }
        if !prev_fg.is_null() && prev_fg != hwnd && IsWindow(prev_fg) != FALSE {
            let _ = force_foreground(prev_fg);
        }
    }
}

/// Safely bring `hwnd` to foreground (if needed), re-verify the fresh frame via `pre_click_verify`,
/// move the cursor reliably (mixed-DPI pen display safe), hover briefly for Unity UI PointerEnter,
/// re-check cursor didn't get pulled away by a pen tablet, click via `SendInput`, and immediately restore
/// cursor, z-order, and previous foreground window.
pub fn perform_focus_and_restore_click<F>(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    pre_click_verify: F,
) -> ClickResult
where
    F: FnOnce(&Frame) -> bool,
{
    if any_pointer_button_down() {
        return ClickResult::AbortedPointerBusy;
    }

    let (prev_fg, prev_z, was_occluded, prev_cursor) = unsafe {
        let fg = GetForegroundWindow();
        let pz = GetWindow(hwnd, GW_HWNDPREV);
        let occluded = !is_target_visible_at(screen_x, screen_y, hwnd);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        (fg, pz, occluded, pt)
    };

    if prev_fg != hwnd && !force_foreground(hwnd) {
        restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
        return ClickResult::AbortedFocusFailed;
    }

    // Safety guard 1: target point must actually belong to the game window
    if !is_target_visible_at(screen_x, screen_y, hwnd) {
        restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
        return ClickResult::AbortedNotVisible;
    }

    // Safety guard 2: TOCTOU check on a fresh frame right before clicking
    let fresh_ok = match capture_window_bgra(hwnd) {
        Some(cap) => pre_click_verify(&cap.frame),
        None => false,
    };
    if !fresh_ok {
        restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
        return ClickResult::AbortedPreCheckFailed;
    }

    // Move cursor reliably (handles mixed-DPI pen displays and detects pen pull-back)
    if !move_cursor_reliably(screen_x, screen_y) {
        restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
        return ClickResult::AbortedCursorFailed;
    }

    // Hover wait so Unity EventSystem processes PointerEnter before PointerDown
    thread::sleep(Duration::from_millis(55));
    // Re-check right before LEFTDOWN so a pen tablet moving in can never misclick elsewhere
    if any_pointer_button_down() {
        restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
        return ClickResult::AbortedPointerBusy;
    }
    if let Some((cx, cy)) = get_cursor_pos_point() {
        if (cx - screen_x).abs() > 4 || (cy - screen_y).abs() > 4 {
            restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
            return ClickResult::AbortedCursorFailed;
        }
    }

    send_mouse_flag(MOUSEEVENTF_LEFTDOWN);
    thread::sleep(Duration::from_millis(55));
    send_mouse_flag(MOUSEEVENTF_LEFTUP);
    thread::sleep(Duration::from_millis(45));

    restore_window_and_focus(hwnd, prev_fg, prev_z, was_occluded, prev_cursor);
    ClickResult::Clicked
}

/// Click only while `hwnd` is already the foreground window (zero focus stealing).
pub fn perform_foreground_only_click<F>(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    pre_click_verify: F,
) -> ClickResult
where
    F: FnOnce(&Frame) -> bool,
{
    if any_pointer_button_down() {
        return ClickResult::AbortedPointerBusy;
    }
    unsafe {
        if GetForegroundWindow() != hwnd {
            return ClickResult::AbortedFocusFailed;
        }
    }
    if !is_target_visible_at(screen_x, screen_y, hwnd) {
        return ClickResult::AbortedNotVisible;
    }
    let fresh_ok = match capture_window_bgra(hwnd) {
        Some(cap) => pre_click_verify(&cap.frame),
        None => false,
    };
    if !fresh_ok {
        return ClickResult::AbortedPreCheckFailed;
    }

    let prev_cursor = match get_cursor_pos_point() {
        Some((x, y)) => POINT { x, y },
        None => POINT::default(),
    };
    if !move_cursor_reliably(screen_x, screen_y) {
        unsafe {
            let _ = SetCursorPos(prev_cursor.x, prev_cursor.y);
        }
        return ClickResult::AbortedCursorFailed;
    }

    thread::sleep(Duration::from_millis(55));
    if any_pointer_button_down() {
        unsafe {
            let _ = SetCursorPos(prev_cursor.x, prev_cursor.y);
        }
        return ClickResult::AbortedPointerBusy;
    }
    if let Some((cx, cy)) = get_cursor_pos_point() {
        if (cx - screen_x).abs() > 4 || (cy - screen_y).abs() > 4 {
            unsafe {
                let _ = SetCursorPos(prev_cursor.x, prev_cursor.y);
            }
            return ClickResult::AbortedCursorFailed;
        }
    }

    send_mouse_flag(MOUSEEVENTF_LEFTDOWN);
    thread::sleep(Duration::from_millis(55));
    send_mouse_flag(MOUSEEVENTF_LEFTUP);
    thread::sleep(Duration::from_millis(45));
    unsafe {
        let _ = SetCursorPos(prev_cursor.x, prev_cursor.y);
    }
    ClickResult::Clicked
}

pub fn get_app_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

pub fn show_error_box(title: &str, message: &str) {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe {
        MessageBoxW(null_mut(), m.as_ptr(), t.as_ptr(), 0x10);
    }
}

pub fn load_default_cursor() -> HCURSOR {
    unsafe { LoadCursorW(null_mut(), IDC_ARROW as *const u16) }
}

pub fn load_default_icon() -> HICON {
    unsafe { LoadIconW(null_mut(), IDI_APPLICATION as *const u16) }
}

pub fn get_module_handle() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guithreadinfo_size_matches_win64() {
        assert_eq!(size_of::<GUITHREADINFO>(), 72);
    }
}

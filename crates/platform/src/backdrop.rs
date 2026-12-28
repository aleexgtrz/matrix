//! A picture of our own between the wallpaper and the icons of the desktop, one window for each screen.
//!
//! The window is a child of Explorer's desktop and belongs to the thread that made it. That thread must go on
//! reading its messages and must not wait for anything, because Explorer then waits for it.
use crate::util::Monitor;
use std::sync::Once;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("MatrizBackdrop");

pub struct Canvas {
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: usize,
    pub h: usize,
    at: (i32, i32),
}

/// The window to live in and the one to stay right below, if the icons are in the same one.
fn place() -> Option<(HWND, Option<HWND>)> {
    unsafe extern "system" fn icons(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                *(l.0 as *mut HWND) = h;
                return false.into();
            }
            true.into()
        }
    }
    unsafe {
        let desk = FindWindowW(w!("Progman"), None).ok()?;
        // Explorer makes a layer behind the icons when it is asked for one.
        let _ = SendMessageTimeoutW(desk, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
        let mut holder = HWND::default();
        let _ = EnumWindows(Some(icons), LPARAM(&mut holder as *mut _ as isize));
        if holder.is_invalid() {
            return None;
        }
        if holder == desk {
            // Since 24H2 everything is in one window: the icons above, the wallpaper below.
            let view = FindWindowExW(Some(desk), None, w!("SHELLDLL_DefView"), None).ok()?;
            return Some((desk, Some(view)));
        }
        // Before, the layer was the next window of its kind.
        FindWindowExW(None, Some(holder), w!("WorkerW"), None).ok().map(|w| (w, None))
    }
}

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let from = HDC(GetWindowLongPtrW(h, GWLP_USERDATA) as _);
                if !from.is_invalid() {
                    let r = p.rcPaint;
                    let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(from), r.left, r.top, SRCCOPY);
                }
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

impl Canvas {
    pub fn new(m: &Monitor) -> Option<Canvas> {
        static CLASSES: Once = Once::new();
        let (parent, below) = place()?;
        unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            CLASSES.call_once(|| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
            });
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: m.w, biHeight: -m.h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bitmap.into());
            let mut c = Canvas { window: HWND::default(), dc, bitmap, old, bits: bits as _, w: m.w as usize, h: m.h as usize, at: (m.x, m.y) };
            let mut p = [POINT { x: m.x, y: m.y }];
            MapWindowPoints(None, Some(parent), &mut p);
            // The desktop has no surface of its own to draw on, so the window brings one: that is what "layered" does here.
            let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY;
            c.window = CreateWindowExW(style, CLASS, w!(""), WS_CHILD | WS_CLIPSIBLINGS, p[0].x, p[0].y, m.w, m.h, Some(parent), None, Some(hi.into()), None).ok()?;
            SetWindowLongPtrW(c.window, GWLP_USERDATA, dc.0 as isize);
            let _ = SetLayeredWindowAttributes(c.window, COLORREF(0), 255, LWA_ALPHA);
            if let Some(b) = below {
                let _ = SetWindowPos(c.window, Some(b), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            Some(c)
        }
    }
    /// One number for each pixel, `0xrrggbb`, row by row from the top.
    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w * self.h)
        }
    }
    /// Bring these parts to the screen: left, top, width, height.
    pub fn show(&self, parts: &[(usize, usize, usize, usize)]) {
        unsafe {
            if !IsWindowVisible(self.window).as_bool() {
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
            let dc = GetDC(Some(self.window));
            for &(x, y, w, h) in parts {
                let _ = BitBlt(dc, x as i32, y as i32, w as i32, h as i32, Some(self.dc), x as i32, y as i32, SRCCOPY);
            }
            ReleaseDC(Some(self.window), dc);
        }
    }
    /// Explorer takes the window with it when it ends.
    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(self.window)).as_bool() }
    }
    /// Whether any of the desktop can be seen on this screen, looked up at some places all over it.
    pub fn seen(&self) -> bool {
        const N: (i32, i32) = (12, 7);
        (0..N.0 * N.1).any(|i| unsafe {
            let x = self.at.0 + (2 * (i % N.0) + 1) * self.w as i32 / (2 * N.0);
            let y = self.at.1 + (2 * (i / N.0) + 1) * self.h as i32 / (2 * N.1);
            let top = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
            let mut name = [0u16; 16];
            let n = GetClassNameW(top, &mut name) as usize;
            matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW")
        })
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.window.is_invalid() {
                SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.window);
            }
            SelectObject(self.dc, self.old);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

/// Sleep for so long, and read the messages of this thread's windows meanwhile.
pub fn rest(ms: u32) {
    unsafe {
        MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

/// A text as dots, this many rows high, in the typeface of Windows: for the scripts nobody has drawn dots for.
/// The width, and row by row whether there is a dot.
pub fn letters(text: &str, rows: usize) -> (usize, Vec<bool>) {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-(rows as i32 * 4 / 5), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, NONANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let old_font = SelectObject(dc, font.into());
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
        let w = size.cx.clamp(1, 4096) as usize;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(rows as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let mut out = vec![false; w * rows];
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, bitmap.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xffffff));
            let _ = TextOutW(dc, 0, (rows as i32 - size.cy) / 2, &wide);
            let _ = GdiFlush();
            let from = std::slice::from_raw_parts(bits as *const u32, w * rows);
            out.iter_mut().zip(from).for_each(|(o, p)| *o = p & 0xff > 127);
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        SelectObject(dc, old_font);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        (w, out)
    }
}

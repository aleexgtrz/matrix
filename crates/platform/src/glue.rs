//! Windows of other programs that stick together. A thread of its own watches what is being
//! dragged, puts windows next to each other, and paints the liquid around them. While nothing
//! is dragged and nothing sticks together it sleeps.
use crate::util::{hwnd, id};
use crate::wins::{class, click_through, cloaked, on_taskbar};
use smooth_core::color::Palette;
use smooth_core::glue::{nearest, Group, Near, Other, Pane, Seam, Side};
use smooth_core::goo::{Drop, Grip, Look, Neck, Scene};
use smooth_core::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How thick the liquid is around a window, in units of the interface.
pub const RIM: f32 = 5.0;
/// Between two that stick together.
const GAP: f32 = 8.0;
/// From here on they are drawn to each other, and from here on they join when let go.
const REACH: f32 = 56.0;
const JOIN: f32 = 30.0;
/// How far a window is dragged with Alt before the others let go of it.
const TEAR: f32 = 26.0;
/// Of the corners of windows in Windows 11.
const RADIUS: f32 = 8.0;
const SLIDE: Duration = Duration::from_millis(190);
const GLOW: Duration = Duration::from_millis(650);
/// How often to look whether everyone is still where they should be.
const LOOK: u32 = 300;

/// How far the liquid has come over a gap.
pub fn nearness(gap: f32) -> f32 {
    ((REACH - gap) / (REACH - GAP)).clamp(0.0, 1.0)
}
/// It lights up where letting go would join the two.
pub fn heat(gap: f32) -> f32 {
    ((JOIN + 6.0 - gap) / 6.0).clamp(0.0, 1.0)
}
pub fn look(p: &Palette, scale: f32) -> Look {
    Look { fill: p.solid.mix(p.text, if p.dark { 0.10 } else { 0.0 }).alpha(1.0), line: p.text.alpha(if p.dark { 0.16 } else { 0.14 }), hot: p.accent, radius: RADIUS * scale, scale }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub on: bool,
    pub pal: Palette,
    /// Without animations.
    pub still: bool,
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
static THREAD: AtomicU32 = AtomicU32::new(0);

/// Tell the thread what is wanted; the first time it is switched on it is started.
pub fn set(s: Settings) {
    let mut now = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if *now == Some(s) {
        return;
    }
    let running = now.is_some_and(|n| n.on) || THREAD.load(SeqCst) != 0;
    *now = Some(s);
    if running {
        unsafe {
            let _ = PostThreadMessageW(THREAD.load(SeqCst), WM_APP, WPARAM(0), LPARAM(0));
        }
    } else if s.on {
        crate::util::thread("glue", run);
    }
}
fn settings() -> Option<Settings> {
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
}

enum Ev {
    DragStart(isize),
    DragEnd(isize),
    Front(isize),
    /// A window went or came.
    Changed(isize),
    /// It was minimized, or is back from it.
    Fold(isize, bool),
    /// On the window over the gaps: hand, and where the pointer is.
    Point(isize, f32, f32),
    Away(isize),
    Press(isize, f32, f32),
    Release,
}
thread_local! {
    static HEARD: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) };
}
fn hear(e: Ev) {
    let first = HEARD.with_borrow_mut(|h| {
        h.push(e);
        h.len() == 1
    });
    // `GetMessageW` calls us without returning. A message that is posted makes it return.
    if first {
        unsafe {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
        return;
    }
    hear(match ev {
        EVENT_SYSTEM_MOVESIZESTART => Ev::DragStart(id(h)),
        EVENT_SYSTEM_MOVESIZEEND => Ev::DragEnd(id(h)),
        EVENT_SYSTEM_FOREGROUND => Ev::Front(id(h)),
        EVENT_SYSTEM_MINIMIZESTART => Ev::Fold(id(h), true),
        EVENT_SYSTEM_MINIMIZEEND => Ev::Fold(id(h), false),
        _ => Ev::Changed(id(h)),
    });
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let at = || {
            let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: (l.0 >> 16 & 0xffff) as i16 as i32 };
            let _ = ClientToScreen(h, &mut p);
            (p.x as f32 + 0.5, p.y as f32 + 0.5)
        };
        match m {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let (x, y) = at();
                hear(Ev::Point(id(h), x, y));
            }
            // WM_MOUSELEAVE
            0x02A3 => hear(Ev::Away(id(h))),
            WM_LBUTTONDOWN => {
                SetCapture(h);
                let (x, y) = at();
                hear(Ev::Press(id(h), x, y));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => hear(Ev::Release),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            // The cursor is set where it is known which gap it is on.
            WM_SETCURSOR => return LRESULT(1),
            WM_CLOSE => {}
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// What is seen of a window, and how much more it is on each side: the invisible edges to grab it by.
fn frame(h: isize) -> Option<(Rect, [f32; 4])> {
    unsafe {
        let (mut r, mut q) = (RECT::default(), RECT::default());
        GetWindowRect(hwnd(h), &mut r).ok()?;
        DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).ok()?;
        Some((from(q), [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e as f32)))
    }
}
fn seen(h: isize) -> Option<Rect> {
    frame(h).map(|f| f.0)
}
/// Put what is seen of a window there. `false` if Windows does not let us.
fn put(h: isize, r: Rect) -> bool {
    let Some((now, [l, t, rr, b])) = frame(h) else { return false };
    if now == r {
        return true;
    }
    let fixed = if resizable(h) { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOSIZE };
    unsafe {
        SetWindowPos(hwnd(h), None, (r.x - l) as i32, (r.y - t) as i32, (r.w + l + rr) as i32, (r.h + t + b) as i32, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | fixed)
            .is_ok()
    }
}
fn resizable(h: isize) -> bool {
    unsafe { WINDOW_STYLE(GetWindowLongW(hwnd(h), GWL_STYLE) as u32).contains(WS_THICKFRAME) }
}
/// Programs that run as administrator are not ours to move.
fn movable(h: isize) -> bool {
    unsafe { SetWindowPos(hwnd(h), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_ok() }
}
fn alive(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() && IsWindowVisible(hwnd(h)).as_bool() }
}
/// It stands where it was put: not minimized, maximized, in full screen or on another desktop.
fn stands(h: isize) -> bool {
    unsafe {
        let w = hwnd(h);
        if !alive(h) || IsIconic(w).as_bool() || IsZoomed(w).as_bool() || cloaked(w) {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).is_ok() && screen(h).is_none_or(|s| from(r) != s.all)
    }
}
struct Screen {
    id: isize,
    all: Rect,
    work: Rect,
    scale: f32,
}
fn screen(h: isize) -> Option<Screen> {
    unsafe {
        let m = MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        Some(Screen { id: m.0 as isize, all: from(i.rcMonitor), work: from(i.rcWork), scale: x as f32 / 96.0 })
    }
}
/// How small a window can get, as far as it says so itself.
fn pane(h: isize, scale: f32) -> Pane {
    let own = seen(h).unwrap_or_default();
    if !resizable(h) {
        return Pane { id: h, min: (own.w, own.h) };
    }
    let mut i = MINMAXINFO::default();
    let mut out = 0usize;
    unsafe { SendMessageTimeoutW(hwnd(h), WM_GETMINMAXINFO, WPARAM(0), LPARAM(&mut i as *mut _ as isize), SMTO_ABORTIFHUNG, 60, Some(&mut out)) };
    let edges = frame(h).map_or([0.0; 4], |f| f.1);
    let least = |said: i32, edges: f32, or: f32, now: f32| (said as f32 - edges).max(or * scale).min(now);
    Pane { id: h, min: (least(i.ptMinTrackSize.x, edges[0] + edges[2], 160.0, own.w), least(i.ptMinTrackSize.y, edges[1] + edges[3], 90.0, own.h)) }
}
/// Every window that is seen, front to back, and whether something can stick to it.
fn all_windows() -> Vec<(isize, Rect, bool)> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        let own = GetCurrentProcessId();
        all.into_iter()
            .filter(|h| {
                let ex = WINDOW_EX_STYLE(GetWindowLongW(*h, GWL_EXSTYLE) as u32);
                IsWindowVisible(*h).as_bool() && !IsIconic(*h).as_bool() && !click_through(ex) && !ex.contains(WS_EX_NOACTIVATE) && crate::wins::pid(*h) != own && !cloaked(*h)
            })
            .filter(|h| !matches!(class(*h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"))
            .filter_map(|h| {
                let r = seen(id(h)).filter(|r| r.w > 0.0 && r.h > 0.0)?;
                Some((id(h), r, on_taskbar(h) && stands(id(h))))
            })
            .collect()
    }
}

/// A window behind others that shows the liquid and lets every click through.
struct Canvas {
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u32,
    room: (i32, i32),
    /// What is painted, as seen from its corner, and where that is.
    shown: Option<(Scene, Look)>,
    at: (i32, i32),
}
impl Canvas {
    fn new() -> Option<Canvas> {
        unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            let window = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None).ok()?;
            quiet(window);
            Some(Canvas { window, dc: CreateCompatibleDC(None), bitmap: HBITMAP::default(), bits: std::ptr::null_mut(), room: (0, 0), shown: None, at: (0, 0) })
        }
    }
    fn paint(&mut self, s: Scene, l: Look, lowest: isize) {
        unsafe {
            // Right behind the last of its windows, so that whatever is in front of them is in front of this.
            if GetWindow(hwnd(lowest), GW_HWNDNEXT).ok() != Some(self.window) {
                let _ = SetWindowPos(self.window, Some(hwnd(lowest)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
            let Some(b) = s.bounds() else { return self.hide() };
            let (s, corner) = (s.moved(-b.x, -b.y), (b.x as i32, b.y as i32));
            if self.shown.as_ref().is_some_and(|x| x.0 == s && x.1 == l) {
                if std::mem::replace(&mut self.at, corner) != corner {
                    let _ = SetWindowPos(self.window, None, corner.0, corner.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
                return;
            }
            let (w, h) = (b.w as i32, b.h as i32);
            if w > self.room.0 || h > self.room.1 {
                let (rw, rh) = ((w.max(self.room.0) + 255) & !255, (h.max(self.room.1) + 255) & !255);
                let i = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: rw, biHeight: -rh, biPlanes: 1, biBitCount: 32, ..Default::default() },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let Ok(new) = CreateDIBSection(Some(self.dc), &i, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
                SelectObject(self.dc, new.into());
                let _ = DeleteObject(self.bitmap.into());
                (self.bitmap, self.bits, self.room) = (new, bits as *mut u32, (rw, rh));
            }
            let _ = GdiFlush();
            s.paint(rect(0.0, 0.0, b.w, b.h), self.room.0 as usize, &l, std::slice::from_raw_parts_mut(self.bits, (self.room.0 * self.room.1) as usize));
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let (at, size, zero) = (POINT { x: corner.0, y: corner.1 }, SIZE { cx: w, cy: h }, POINT::default());
            let _ = UpdateLayeredWindow(self.window, None, Some(&at), Some(&size), Some(self.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA);
            if self.shown.is_none() {
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
            (self.shown, self.at) = (Some((s, l)), corner);
        }
    }
    fn hide(&mut self) {
        if self.shown.take().is_some() {
            unsafe {
                let _ = ShowWindow(self.window, SW_HIDE);
            }
        }
    }
}
impl std::ops::Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}
/// Full-screen detectors, "show desktop" and the like leave it alone.
fn quiet(h: HWND) {
    unsafe {
        let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
    }
}

/// An invisible window over the gaps of a group, by which they are dragged.
struct Grab {
    window: HWND,
    at: Rect,
    seams: Vec<Rect>,
    shown: bool,
}
impl Grab {
    fn new() -> Option<Grab> {
        unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            let window = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None).ok()?;
            quiet(window);
            Some(Grab { window, at: Rect::default(), seams: vec![], shown: false })
        }
    }
    /// Over these gaps, in front of its windows but behind everything that is in front of them.
    fn place(&mut self, area: Rect, seams: Vec<Rect>, first: isize) {
        unsafe {
            if (self.at, &self.seams) != (area, &seams) {
                let all = CreateRectRgn(0, 0, 0, 0);
                for s in &seams {
                    let one = CreateRectRgn((s.x - area.x) as i32, (s.y - area.y) as i32, (s.right() - area.x) as i32, (s.bottom() - area.y) as i32);
                    CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
                    let _ = DeleteObject(one.into());
                }
                let _ = SetWindowPos(self.window, None, area.x as i32, area.y as i32, area.w as i32, area.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                SetWindowRgn(self.window, Some(all), false);
                (self.at, self.seams) = (area, seams);
            }
            let before = GetWindow(hwnd(first), GW_HWNDPREV).ok();
            if before != Some(self.window) {
                let after = before.filter(|b| !WINDOW_EX_STYLE(GetWindowLongW(*b, GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST)).unwrap_or(HWND_TOP);
                let _ = SetWindowPos(self.window, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
            if !std::mem::replace(&mut self.shown, true) {
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
    }
    fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            unsafe {
                let _ = ShowWindow(self.window, SW_HIDE);
            }
        }
    }
}
impl std::ops::Drop for Grab {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Windows that stick together, and what is on screen for them.
struct Bunch {
    group: Group,
    scale: f32,
    canvas: Option<Canvas>,
    grab: Option<Grab>,
    /// The gap under the pointer.
    hover: Option<Seam>,
    /// One of them is minimized or on another desktop.
    away: Vec<isize>,
    /// Who was told to go down or come up with the others, so that it is not taken for the user's doing.
    told: Vec<(isize, bool, Instant)>,
    /// How often in a row somebody did not get as small as wanted.
    tries: u32,
    /// Tell when one of them goes.
    hooks: Vec<HWINEVENTHOOK>,
}
impl Bunch {
    fn new(group: Group, scale: f32, canvas: Option<Canvas>) -> Bunch {
        Bunch { group, scale, canvas, grab: Grab::new(), hover: None, away: vec![], told: vec![], tries: 0, hooks: vec![] }
    }
    fn listen(&mut self) {
        self.deaf();
        let mut threads: Vec<u32> = self.ids().into_iter().map(|h| unsafe { GetWindowThreadProcessId(hwnd(h), None) }).filter(|t| *t != 0).collect();
        threads.sort();
        threads.dedup();
        for t in threads {
            self.hooks.push(unsafe { SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, None, Some(hook), 0, t, WINEVENT_OUTOFCONTEXT) });
        }
    }
    fn deaf(&mut self) {
        for h in self.hooks.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
    }
    fn ids(&self) -> Vec<isize> {
        self.group.slots().iter().map(|s| s.0.id).collect()
    }
}
impl std::ops::Drop for Bunch {
    fn drop(&mut self) {
        self.deaf();
    }
}

struct Drag {
    id: isize,
    start: Rect,
    /// It was maximized, so it changes its size by being moved.
    large: bool,
    last: Rect,
    /// The group it is in, as it was when the drag began, and how large things were there.
    group: Option<Group>,
    scale: f32,
    /// Its edges are being dragged, not the window.
    resized: bool,
    /// Let go at the edge of the screen, Windows has given it another size.
    snapped: bool,
    others: Vec<(isize, Rect, bool)>,
    near: Option<Near>,
    allowed: HashMap<isize, bool>,
    /// When it was last seen that it is really being dragged.
    asked: Instant,
}
struct Pull {
    window: isize,
    seam: Seam,
    /// From the middle of the gap to the pointer.
    off: f32,
    to: Option<f32>,
}
struct Slide {
    id: isize,
    from: Rect,
    to: Rect,
    since: Instant,
}
/// Two that have just joined, still glowing.
struct Joined {
    a: isize,
    b: isize,
    side: Side,
    since: Instant,
}

struct Glue {
    set: Settings,
    bunches: Vec<Bunch>,
    drag: Option<Drag>,
    /// For two that are close but do not belong together yet.
    loose: Option<Canvas>,
    pull: Option<Pull>,
    slides: Vec<Slide>,
    joined: Vec<Joined>,
    /// How much of its rim each window has.
    rims: HashMap<isize, f32>,
    /// When to see whether everyone has got where they were sent.
    check: Option<Instant>,
}

const CLASS: PCWSTR = w!("MatrixGlue");

fn run() {
    unsafe {
        THREAD.store(GetCurrentThreadId(), SeqCst);
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&wc);
        for (a, b) in [
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let Some(set) = settings() else { return };
        let mut g = Glue { set, bunches: vec![], drag: None, loose: None, pull: None, slides: vec![], joined: vec![], rims: HashMap::new(), check: None };
        let mut timer = 0;
        let mut m = MSG::default();
        loop {
            let busy = g.busy();
            let wanted = !g.bunches.is_empty() && !busy;
            if wanted != (timer != 0) {
                if wanted {
                    timer = SetTimer(None, 0, LOOK, None);
                } else {
                    let _ = KillTimer(None, std::mem::take(&mut timer));
                }
            }
            if !busy && !GetMessageW(&mut m, None, 0, 0).as_bool() {
                return;
            }
            let mut more = !busy;
            loop {
                if more {
                    match m.message {
                        WM_APP => g.renew(),
                        WM_TIMER => g.see(),
                        _ => {
                            DispatchMessageW(&m);
                        }
                    }
                }
                more = PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool();
                if !more {
                    break;
                }
                if m.message == WM_QUIT {
                    return;
                }
            }
            for e in HEARD.take() {
                g.event(e);
            }
            if g.busy() {
                g.step();
                // One picture for each one of the screen.
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }
    }
}

impl Glue {
    fn busy(&self) -> bool {
        self.drag.is_some() || self.pull.is_some() || !self.slides.is_empty() || !self.joined.is_empty() || self.check.is_some() || self.rims.iter().any(|(h, r)| *r != self.rim(*h))
    }
    fn renew(&mut self) {
        if let Some(s) = settings() {
            self.set = s;
        }
        if !self.set.on {
            (self.drag, self.pull, self.loose, self.check) = (None, None, None, None);
            self.bunches.clear();
            self.slides.clear();
            self.joined.clear();
            self.rims.clear();
        }
        self.paint();
    }
    fn of(&self, h: isize) -> Option<usize> {
        self.bunches.iter().position(|b| b.group.has(h))
    }
    fn behind(&self, window: isize) -> Option<usize> {
        self.bunches.iter().position(|b| b.grab.as_ref().is_some_and(|g| id(g.window) == window))
    }

    fn event(&mut self, e: Ev) {
        if !self.set.on {
            return;
        }
        match e {
            Ev::DragStart(h) => self.start(h),
            Ev::DragEnd(h) => {
                if self.drag.as_ref().is_some_and(|d| d.id == h) {
                    self.end();
                }
            }
            Ev::Front(h) => self.raise(h),
            Ev::Fold(h, down) => self.fold(h, down),
            Ev::Changed(h) => {
                if self.of(h).is_some() {
                    self.see();
                }
            }
            Ev::Point(w, x, y) => {
                if let Some(p) = &mut self.pull {
                    p.to = Some(if p.seam.across { x } else { y } - p.off);
                    return;
                }
                let Some(n) = self.behind(w) else { return };
                let s = self.bunches[n].group.seam_at(x, y);
                if let Some(s) = &s {
                    unsafe {
                        if let Ok(c) = LoadCursorW(None, if s.across { IDC_SIZEWE } else { IDC_SIZENS }) {
                            SetCursor(Some(c));
                        }
                    }
                }
                if s != self.bunches[n].hover {
                    self.bunches[n].hover = s;
                    self.paint();
                }
            }
            Ev::Away(w) => {
                if let Some(n) = self.behind(w).filter(|_| self.pull.is_none()) {
                    self.bunches[n].hover = None;
                    self.paint();
                }
            }
            Ev::Press(w, x, y) => {
                let Some(n) = self.behind(w) else { return };
                let Some(seam) = self.bunches[n].group.seam_at(x, y) else { return };
                self.slides.clear();
                let off = if seam.across { x - seam.at.cx() } else { y - seam.at.cy() };
                self.bunches[n].tries = 0;
                self.pull = Some(Pull { window: w, seam, off, to: None });
            }
            Ev::Release => {
                if self.pull.is_some() {
                    self.follow();
                    self.pull = None;
                    self.soon();
                }
            }
        }
    }
    fn soon(&mut self) {
        self.check = Some(Instant::now() + Duration::from_millis(220));
    }

    fn start(&mut self, h: isize) {
        if self.pull.is_some() || !on_taskbar(hwnd(h)) || !movable(h) {
            return;
        }
        let Some(start) = seen(h) else { return };
        self.slides.retain(|s| s.id != h);
        let n = self.of(h);
        let (group, scale) = (n.map(|n| self.bunches[n].group.clone()), n.map_or(1.0, |n| self.bunches[n].scale));
        let large = unsafe { IsZoomed(hwnd(h)).as_bool() };
        self.drag = Some(Drag { id: h, start, large, last: start, group, scale, resized: false, snapped: false, others: all_windows(), near: None, allowed: HashMap::new(), asked: Instant::now() });
    }

    /// The window has been moved a little further.
    fn drag(&mut self, last: bool) {
        let Some(mut d) = self.drag.take() else { return };
        let Some(now) = seen(d.id).filter(|_| alive(d.id)) else {
            self.see();
            return;
        };
        // If the end of it was missed.
        if !last && d.asked.elapsed() > Duration::from_millis(1500) && !dragging(d.id) {
            self.drag = Some(d);
            return self.end();
        }
        if d.asked.elapsed() > Duration::from_millis(1500) {
            d.asked = Instant::now();
        }
        let same = |a: f32, b: f32| (a - b).abs() < 1.0;
        let s = d.start;
        let sized = !same(s.w, now.w) || !same(s.h, now.h);
        let jumped = !same(d.last.w, now.w) || !same(d.last.h, now.h);
        d.snapped |= jumped && !d.resized && d.last != d.start && (last || !held());
        d.resized = sized && !d.large && !d.snapped && (same(s.x, now.x) || same(s.right(), now.right())) && (same(s.y, now.y) || same(s.bottom(), now.bottom()));
        let k = screen(d.id).map_or(1.0, |s| s.scale);
        if d.resized {
            d.near = None;
            if let (Some(was), Some(n)) = (&d.group, self.of(d.id)) {
                if now != d.last {
                    let mut g = was.clone();
                    g.stretch(d.id, now);
                    self.bunches[n].group = g;
                    self.send(n, d.id);
                }
            }
        } else {
            // With Alt held it comes off. One that filled the screen was not with the others anyway.
            let off = d.large || unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
            if d.group.is_some() && off && (now.x - s.x).hypot(now.y - s.y) > TEAR * k {
                d.group = None;
                self.land(d.id);
                self.leave(d.id);
                d.others = all_windows();
            }
            if let (Some(was), Some(n), true) = (&d.group, self.of(d.id), now != d.last && !d.large && !d.snapped) {
                let mut g = was.clone();
                if k != d.scale {
                    g.scale(k / d.scale);
                }
                g.carry(d.id, now.x, now.y);
                let b = &mut self.bunches[n];
                (b.group, b.scale, b.hover) = (g, k, None);
                let ids = b.ids();
                self.slides.retain(|s| !ids.contains(&s.id));
                self.send(n, d.id);
            }
            d.near = if d.group.is_none() { self.near(&mut d, now, k) } else { None };
        }
        d.last = now;
        self.drag = Some(d);
    }
    fn near(&self, d: &mut Drag, now: Rect, k: f32) -> Option<Near> {
        // With Shift held nothing sticks.
        if unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0 || !stands(d.id) {
            return None;
        }
        let here = screen(d.id)?.id;
        let others: Vec<Other> = d
            .others
            .iter()
            .filter(|o| o.0 != d.id)
            .map(|(h, r, ok)| {
                let group = self.of(*h).map(|n| &self.bunches[n].group);
                let at = group.and_then(|g| g.slots().into_iter().find(|s| s.0.id == *h)).map_or(*r, |s| s.1);
                let open = if *ok { group.map_or([true; 4], |g| g.open(*h)) } else { [false; 4] };
                Other { id: *h, at, open }
            })
            .collect();
        let n = nearest(now, &others, REACH * k)?;
        let ok = *d.allowed.entry(n.id).or_insert_with(|| stands(n.id) && movable(n.id) && screen(n.id).is_some_and(|s| s.id == here));
        ok.then_some(n)
    }
    /// It was let go.
    fn end(&mut self) {
        self.drag(true);
        let Some(mut d) = self.drag.take() else { return };
        let Some(s) = screen(d.id) else { return };
        if d.resized || d.group.is_some() {
            if !d.resized && d.last != d.start {
                self.land(d.id);
            }
            if let Some(n) = self.of(d.id) {
                self.bunches[n].tries = 0;
                self.arrange(n);
            }
            return;
        }
        let now = d.last;
        // Dropped at the edge of the screen, Windows has given it another size.
        let Some(near) = self.near(&mut d, now, s.scale).filter(|n| n.gap <= JOIN * s.scale) else { return };
        let new = pane(d.id, s.scale);
        let n = match self.of(near.id) {
            Some(n) => {
                self.bunches[n].group.add(near.id, near.side, new, now);
                n
            }
            None => {
                let Some(at) = seen(near.id) else { return };
                let g = Group::pair((pane(near.id, s.scale), at), (new, now), near.side, (GAP * s.scale).round(), s.work);
                self.bunches.push(Bunch::new(g, s.scale, self.loose.take()));
                self.bunches.len() - 1
            }
        };
        self.bunches[n].tries = 0;
        self.bunches[n].listen();
        self.joined.push(Joined { a: near.id, b: d.id, side: near.side, since: Instant::now() });
        self.raise(d.id);
        self.arrange(n);
    }

    /// Put everyone but one where they belong, at once.
    fn send(&self, n: usize, but: isize) {
        let b = &self.bunches[n];
        for (p, r) in b.group.slots() {
            if p.id != but && !b.away.contains(&p.id) {
                put(p.id, r);
            }
        }
    }
    /// The group was carried, perhaps over an edge or to another screen: it goes where this window is.
    fn land(&mut self, h: isize) {
        let (Some(n), Some(s)) = (self.of(h), screen(h)) else { return };
        let b = &mut self.bunches[n];
        if s.scale != b.scale {
            b.group.scale(s.scale / b.scale);
            b.scale = s.scale;
        }
        b.group.land(s.work);
    }
    /// One was minimized or is back, and the others go with it.
    fn fold(&mut self, h: isize, down: bool) {
        let Some(n) = self.of(h) else { return };
        let b = &mut self.bunches[n];
        b.told.retain(|t| t.2.elapsed() < Duration::from_millis(1200));
        if let Some(i) = b.told.iter().position(|t| (t.0, t.1) == (h, down)) {
            b.told.remove(i);
        } else {
            for o in b.ids().into_iter().filter(|o| *o != h) {
                unsafe {
                    let w = hwnd(o);
                    let there = IsIconic(w).as_bool() == down && !b.told.iter().any(|t| (t.0, t.1) == (o, !down));
                    if there || !alive(o) || cloaked(w) {
                        continue;
                    }
                    // Of those that go down each may just have become the active one, and has to pass that on.
                    let _ = ShowWindowAsync(w, if down { SW_MINIMIZE } else { SW_SHOWNOACTIVATE });
                }
                b.told.push((o, down, Instant::now()));
            }
        }
        self.see();
    }

    /// Send everyone in a group to their place.
    fn arrange(&mut self, n: usize) {
        let b = &self.bunches[n];
        for (p, to) in b.group.slots() {
            self.slides.retain(|s| s.id != p.id);
            if b.away.contains(&p.id) {
                continue;
            }
            let Some(from) = seen(p.id).filter(|r| *r != to) else { continue };
            if self.set.still {
                put(p.id, to);
            } else {
                self.slides.push(Slide { id: p.id, from, to, since: Instant::now() });
            }
        }
        self.soon();
    }
    fn slide(&mut self) {
        let now = Instant::now();
        let mut lost = vec![];
        self.slides.retain(|s| {
            let t = ((now - s.since).as_secs_f32() / SLIDE.as_secs_f32()).min(1.0);
            let e = 1.0 - (1.0 - t).powi(3);
            let m = |a: f32, b: f32| (a + (b - a) * e).round();
            if !put(s.id, if t >= 1.0 { s.to } else { rect(m(s.from.x, s.to.x), m(s.from.y, s.to.y), m(s.from.w, s.to.w), m(s.from.h, s.to.h)) }) {
                lost.push(s.id);
                return false;
            }
            t < 1.0
        });
        for h in lost {
            self.leave(h);
        }
    }
    /// A window goes its own way; the others close up.
    fn leave(&mut self, h: isize) {
        let Some(n) = self.of(h) else { return };
        self.slides.retain(|s| s.id != h);
        self.joined.retain(|j| j.a != h && j.b != h);
        self.bunches[n].group.remove(h);
        self.bunches[n].hover = None;
        if self.bunches[n].group.len() < 2 {
            // Its picture is still needed until the rims are gone.
            let mut b = self.bunches.remove(n);
            if self.loose.is_none() {
                self.loose = b.canvas.take();
            }
        } else {
            self.bunches[n].listen();
            self.arrange(n);
        }
    }
    fn follow(&mut self) {
        let Some(p) = &mut self.pull else { return };
        let (Some(to), window, seam) = (p.to.take(), p.window, p.seam.clone()) else { return };
        let Some(n) = self.behind(window) else { return };
        self.bunches[n].group.pull(&seam, to);
        self.send(n, 0);
        self.bunches[n].hover = self.bunches[n].group.seams().into_iter().find(|s| s.is(&seam));
    }
    /// One of a group comes to the front, and the others with it.
    fn raise(&mut self, h: isize) {
        let Some(n) = self.of(h) else { return };
        let mut after = h;
        unsafe {
            if WINDOW_EX_STYLE(GetWindowLongW(hwnd(h), GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST) {
                return;
            }
            for o in self.bunches[n].ids().into_iter().filter(|o| *o != h && stands(*o)) {
                let _ = SetWindowPos(hwnd(o), Some(hwnd(after)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
                after = o;
            }
        }
        self.soon();
    }

    /// Is everyone still there, and where they should be?
    fn see(&mut self) {
        if self.pull.is_some() || self.drag.as_ref().is_some_and(|d| d.resized || d.group.is_some()) {
            return;
        }
        let still = self.slides.is_empty() && self.check.is_none();
        let mut gone = vec![];
        for n in 0..self.bunches.len() {
            let (mut again, mut back) = (false, false);
            let b = &mut self.bunches[n];
            for (p, slot) in b.group.slots() {
                if !alive(p.id) {
                    gone.push(p.id);
                    continue;
                }
                let away = !stands(p.id);
                if away != b.away.contains(&p.id) {
                    b.away.retain(|h| *h != p.id);
                    if away {
                        b.away.push(p.id);
                    } else {
                        // Back again, perhaps to where it was before all this.
                        (again, back) = (true, true);
                        self.rims.remove(&p.id);
                    }
                    continue;
                }
                if away || !still || self.drag.as_ref().is_some_and(|d| d.id == p.id) {
                    continue;
                }
                let Some(r) = seen(p.id).filter(|r| *r != slot) else { continue };
                let (wider, higher) = (r.w > slot.w + 1.5, r.h > slot.h + 1.5);
                if (wider || higher) && resizable(p.id) && b.tries < 4 {
                    b.tries += 1;
                    b.group.least(p.id, (if wider { r.w } else { p.min.0 }, if higher { r.h } else { p.min.1 }));
                    again = true;
                } else if (r.x - slot.x).abs() > 3.0 || (r.y - slot.y).abs() > 3.0 {
                    // Somebody else has moved it: a shortcut, or the program itself.
                    gone.push(p.id);
                }
            }
            if let Some(s) = b.ids().iter().find(|h| !b.away.contains(h)).and_then(|h| screen(*h)) {
                let was = b.group.area;
                if s.scale == b.scale {
                    b.group.within(s.work);
                }
                again |= b.group.area != was;
            }
            if again {
                self.arrange(n);
            }
            if back {
                self.raise(id(unsafe { GetForegroundWindow() }));
            }
        }
        for h in gone {
            self.leave(h);
        }
        self.rims.retain(|h, _| alive(*h));
        self.paint();
    }

    /// How much of a rim a window should have.
    fn rim(&self, h: isize) -> f32 {
        if self.of(h).is_some() {
            return 1.0;
        }
        match self.drag.as_ref().and_then(|d| Some((d, d.near?))) {
            Some((d, n)) if n.id == h || d.id == h => nearness(n.gap / screen(h).map_or(1.0, |s| s.scale)),
            _ => 0.0,
        }
    }
    fn step(&mut self) {
        self.drag(false);
        self.follow();
        self.slide();
        self.joined.retain(|j| j.since.elapsed() < GLOW);
        let mut all: Vec<isize> = self.bunches.iter().flat_map(|b| b.ids()).chain(self.rims.keys().copied()).collect();
        all.extend(self.drag.as_ref().and_then(|d| Some([d.id, d.near?.id])).into_iter().flatten());
        all.sort();
        all.dedup();
        for h in all {
            let to = self.rim(h);
            let now = self.rims.get(&h).copied().unwrap_or(0.0);
            let next = if self.set.still || (to - now).abs() < 0.02 { to } else { now + (to - now) * 0.3 };
            if next == 0.0 {
                self.rims.remove(&h);
            } else {
                self.rims.insert(h, next);
            }
        }
        if self.check.is_some_and(|t| t <= Instant::now()) && self.slides.is_empty() {
            self.check = None;
            self.see();
        }
        self.paint();
    }

    /// What reaches from one window to the next, given where both are now.
    fn neck(&self, a: isize, b: isize, side: Side, k: f32, glow: Option<f32>) -> Option<Neck> {
        let rim = |h: isize| self.rims.get(&h).copied().unwrap_or(0.0);
        let rim = RIM * k * rim(a).min(rim(b));
        let (a, b) = (seen(a)?, seen(b)?);
        let across = matches!(side, Side::Left | Side::Right);
        let (a, b) = if matches!(side, Side::Left | Side::Top) { (b, a) } else { (a, b) };
        let (y, x) = (a.y.max(b.y), a.x.max(b.x));
        let at = if across { rect(a.right(), y, b.x - a.right(), a.bottom().min(b.bottom()) - y) } else { rect(x, a.bottom(), a.right().min(b.right()) - x, b.y - a.bottom()) };
        if at.w <= 0.0 || at.h <= 0.0 {
            return None;
        }
        let gap = if across { at.w } else { at.h } / k;
        Some(Neck { at, across, grown: nearness(gap), rim, heat: glow.unwrap_or_else(|| heat(gap)) })
    }
    fn paint(&mut self) {
        let order: Vec<isize> = if self.bunches.is_empty() && self.rims.is_empty() { vec![] } else { all_windows().into_iter().map(|w| w.0).collect() };
        let first = |of: &[isize]| order.iter().find(|h| of.contains(h)).copied();
        let last = |of: &[isize]| order.iter().rev().find(|h| of.contains(h)).copied();
        let drops = |of: &[isize], k: f32| -> Vec<Drop> { of.iter().filter_map(|h| Some(Drop { at: seen(*h)?, rim: RIM * k * self.rims.get(h).copied().unwrap_or(0.0) })).collect() };
        // What is being dragged, and what it is close to.
        let close = self.drag.as_ref().and_then(|d| Some((d.id, d.near?)));
        let mut taken: Vec<isize> = vec![];
        let mut scenes = vec![];
        for b in &self.bunches {
            let k = b.scale;
            let mut ids: Vec<isize> = b.ids().into_iter().filter(|h| !b.away.contains(h) && stands(*h)).collect();
            if ids.is_empty() {
                scenes.push(None);
                continue;
            }
            let behind = last(&ids);
            let front = first(&ids);
            let pulled = self.pull.as_ref().is_some_and(|p| b.grab.as_ref().is_some_and(|g| id(g.window) == p.window))
                || self.drag.as_ref().is_some_and(|d| b.group.has(d.id) && b.group != *d.group.as_ref().unwrap_or(&b.group));
            let mut s = Scene::default();
            if pulled {
                // The windows follow a little later, so it is there where they will be.
                s.solid = true;
                s.drops = b.group.slots().into_iter().filter(|x| ids.contains(&x.0.id)).map(|x| Drop { at: x.1, rim: RIM * k }).collect();
            } else {
                if let Some((d, n)) = close.filter(|c| b.group.has(c.1.id)) {
                    s.necks.extend(self.neck(n.id, d, n.side, k, None));
                    ids.push(d);
                }
                s.drops = drops(&ids, k);
                for j in self.joined.iter().filter(|j| b.group.has(j.a) && b.group.has(j.b)) {
                    let t = j.since.elapsed().as_secs_f32() / GLOW.as_secs_f32();
                    s.necks.extend(self.neck(j.a, j.b, j.side, k, Some((1.0 - t).clamp(0.0, 1.0))));
                }
            }
            if let Some(h) = &b.hover {
                let (long, thin) = ((34.0 * k).min(if h.across { h.at.h } else { h.at.w } * 0.5), 3.0 * k);
                let p = &self.set.pal;
                let color = if self.pull.is_some() { p.accent } else { p.text.alpha(0.75) };
                s.grips.push(Grip { at: if h.across { h.at.center(thin, long) } else { h.at.center(long, thin) }, color });
            }
            taken.extend(&ids);
            let whole = b.away.is_empty() && self.drag.as_ref().is_none_or(|d| !b.group.has(d.id));
            scenes.push(behind.zip(front).map(|(l, f)| (s, l, f, whole)));
        }
        let mut free: Vec<isize> = self.rims.keys().copied().filter(|h| !taken.contains(h) && self.of(*h).is_none() && stands(*h)).collect();
        free.sort();
        let k = free.first().and_then(|h| screen(*h)).map_or(1.0, |s| s.scale);
        let mut s = Scene { drops: drops(&free, k), ..Default::default() };
        if let Some((d, n)) = close.filter(|c| self.of(c.1.id).is_none()) {
            s.necks.extend(self.neck(n.id, d, n.side, k, None));
        }
        let behind = last(&free);
        let pal = self.set.pal;
        for (b, x) in self.bunches.iter_mut().zip(scenes) {
            let Some((s, behind, front, whole)) = x else {
                b.canvas.iter_mut().for_each(Canvas::hide);
                b.grab.iter_mut().for_each(Grab::hide);
                continue;
            };
            if b.canvas.is_none() {
                b.canvas = Canvas::new();
            }
            if let Some(c) = &mut b.canvas {
                c.paint(s, look(&pal, b.scale), behind);
            }
            if let Some(g) = &mut b.grab {
                if whole {
                    g.place(b.group.area, b.group.seams().into_iter().map(|s| s.at).collect(), front);
                } else {
                    g.hide();
                }
            }
        }
        match behind {
            Some(h) => {
                if self.loose.is_none() {
                    self.loose = Canvas::new();
                }
                if let Some(c) = &mut self.loose {
                    c.paint(s, look(&pal, k), h);
                }
            }
            None => self.loose = None,
        }
    }
}

fn held() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}
/// Is a window still being moved or resized by its user?
fn dragging(h: isize) -> bool {
    unsafe {
        if held() {
            return true;
        }
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(h), None), &mut i).is_ok() && i.flags.contains(GUI_INMOVESIZE)
    }
}

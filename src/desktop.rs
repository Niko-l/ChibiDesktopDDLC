//! Огляд вікон і моніторів Windows.
use std::collections::HashMap;
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::Threading::*, UI::WindowsAndMessaging::*};

pub struct Item { pub id: isize, pub r: RECT, pub app: bool, pub platform: bool, pub hide: bool }
#[derive(Default)]
pub struct Scan { pub items: Vec<Item>, pub maximized: bool, names: HashMap<(isize, u32), String> }
#[derive(Clone, PartialEq, Debug)]
pub struct Mon { pub name: String, pub r: [i32; 4], pub work: [i32; 4], pub primary: bool }

fn h(id: isize) -> HWND { id as HWND }

pub fn class(w: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(w, b.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn is_desktop(c: &str) -> bool { c == "Progman" || c == "WorkerW" }

/// Видимі межі вікна без невидимої рамки.
pub fn bounds(id: isize) -> Option<RECT> {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        if DwmGetWindowAttribute(h(id), DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as _, 16) == 0
            || GetWindowRect(h(id), &mut r) != 0 { Some(r) } else { None }
    }
}
/// Вікно закрито, згорнуто чи розгорнуто на весь екран.
pub fn gone(id: isize) -> bool { unsafe { IsWindowVisible(h(id)) == 0 || IsIconic(h(id)) != 0 || IsZoomed(h(id)) != 0 } }

fn exe(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return String::new(); }
        let (mut b, mut n) = ([0u16; 520], 520u32);
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 { return String::new(); }
        String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

unsafe extern "system" fn collect(w: HWND, l: LPARAM) -> BOOL { (*(l as *mut Vec<HWND>)).push(w); 1 }

impl Scan {
    /// Збирає видимі вікна згори донизу; зупиняється на робочому столі.
    pub fn update(&mut self, pets: &[isize], hide: &[String], home: (i32, i32)) {
        self.items.clear();
        self.maximized = false;
        let mut all: Vec<HWND> = Vec::with_capacity(512);
        let mut seen = Vec::new();
        unsafe {
            EnumWindows(Some(collect), &mut all as *mut _ as LPARAM);
            let me = GetCurrentProcessId();
            for w in all {
                if IsWindowVisible(w) == 0 || IsIconic(w) != 0 { continue; }
                let id = w as isize;
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                if pid == me {
                    if pets.contains(&id) { if let Some(r) = bounds(id) { self.items.push(Item { id, r, app: false, platform: false, hide: false }); } }
                    continue;
                }
                let c = class(w);
                let mut wr: RECT = std::mem::zeroed();
                GetWindowRect(w, &mut wr);
                if is_desktop(&c) { if wr.right - wr.left > 600 && wr.bottom - wr.top > 400 { break; } continue; }
                let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
                let st = GetWindowLongW(w, GWL_STYLE) as u32;
                if ex & WS_EX_TRANSPARENT != 0 || ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_APPWINDOW == 0 { continue; }
                if ex & WS_EX_NOACTIVATE != 0 || GetWindowTextLengthW(w) == 0 && c != "CabinetWClass" { continue; }
                if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" { continue; }
                let mut cloak = 0u32;
                DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, &mut cloak as *mut _ as _, 4);
                if cloak != 0 { continue; }
                let Some(r) = bounds(id) else { continue };
                if r.right - r.left < 60 || r.bottom - r.top < 60 { continue; }
                let name = self.names.entry((id, pid)).or_insert_with(|| exe(pid)).clone();
                seen.push((id, pid));
                if IsZoomed(w) != 0 && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(POINT { x: home.0, y: home.1 }, MONITOR_DEFAULTTOPRIMARY) { self.maximized = true; }
                let framed = st & (WS_CAPTION | WS_THICKFRAME) != 0;
                self.items.push(Item { id, r, app: true, platform: framed && IsZoomed(w) == 0 && r.right - r.left > 200, hide: hide.contains(&name) });
            }
        }
        self.names.retain(|k, _| seen.contains(k));
    }
    /// Унікальні імена відкритих програм.
    pub fn apps(&self) -> Vec<String> {
        let mut v: Vec<String> = self.names.values().filter(|s| !s.is_empty()).cloned().collect();
        v.sort(); v.dedup(); v
    }
}

/// Активне вікно разом із власником (для діалогів). None: активні ми самі, панель чи щось службове, тож лишається попереднє.
pub fn active(known: impl Fn(isize) -> bool) -> Option<Vec<isize>> {
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() { return None; }
        if is_desktop(&class(w)) { return Some(vec![]); }
        let mut v = vec![w as isize, GetAncestor(w, GA_ROOTOWNER) as isize];
        v.dedup();
        v.retain(|&id| known(id));
        if v.is_empty() { None } else { Some(v) }
    }
}

/// Чи активна програма, що займає весь монітор (гра, відео, F11).
pub fn fullscreen() -> bool {
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() || IsWindowVisible(w) == 0 || IsIconic(w) != 0 { return false; }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == GetCurrentProcessId() { return false; }
        let c = class(w);
        if is_desktop(&c) || matches!(c.as_str(), "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame"
            | "ForegroundStaging" | "Windows.UI.Core.CoreWindow" | "LockScreenBackstopFrame") { return false; }
        if IsZoomed(w) != 0 && GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { return false; }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(w, &mut r);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return false; }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

unsafe extern "system" fn add_mon(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
    let mut mi: MONITORINFOEXW = std::mem::zeroed();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(m, &mut mi as *mut _ as _) != 0 {
        let a = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
        (*(l as *mut Vec<Mon>)).push(Mon { name: String::from_utf16_lossy(&mi.szDevice[..n]).trim_start_matches("\\\\.\\").to_string(),
            r: a(mi.monitorInfo.rcMonitor), work: a(mi.monitorInfo.rcWork), primary: mi.monitorInfo.dwFlags & 1 != 0 });
    }
    1
}
/// Усі монітори, основний перший.
pub fn monitors() -> Vec<Mon> {
    let mut v: Vec<Mon> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add_mon), &mut v as *mut _ as LPARAM); }
    v.sort_by_key(|m| (!m.primary, m.r[0], m.r[1]));
    v
}

/// Лівий і правий край усіх моніторів разом.
pub fn sides() -> (f32, f32) {
    unsafe { let l = GetSystemMetrics(SM_XVIRTUALSCREEN); (l as f32, (l + GetSystemMetrics(SM_CXVIRTUALSCREEN)) as f32) }
}

fn place(id: isize, after: HWND) {
    unsafe { SetWindowPos(h(id), after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING); }
}
pub fn raise(id: isize) { place(id, HWND_TOPMOST) }
pub fn topmost(id: isize) -> bool { unsafe { GetWindowLongW(h(id), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 } }
/// Тримає вікно чібі просто під шаром снігу, щоб ноги тонули в кучугурі.
pub fn under(id: isize, over: isize) {
    unsafe {
        let mut w = GetWindow(h(id), GW_HWNDPREV);
        while !w.is_null() { if w == h(over) { return; } w = GetWindow(w, GW_HWNDPREV); }
    }
    place(id, h(over));
}
fn hits(a: &RECT, b: &RECT) -> bool { a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom }

/// Режим «Робочий стіл»: нижче всіх вікон, але над самим столом (також після Win+D).
pub fn order_desktop(id: isize, s: &Scan) {
    match s.items.iter().position(|i| i.id == id) {
        None => if !topmost(id) { place(id, HWND_TOPMOST) },
        Some(p) => {
            let others = s.items.iter().any(|i| i.app);
            if topmost(id) { if others { place(id, HWND_NOTOPMOST); place(id, HWND_BOTTOM); } }
            else if s.items[p + 1..].iter().any(|i| i.app) { place(id, HWND_BOTTOM); }
        }
    }
}

/// Режим «Панель і вікна»: поверх усього, але позаду вибраних програм.
/// over: шар снігу, під яким чібі стоїть, коли ховатися не треба.
pub fn order_panel(id: isize, body: RECT, s: &Scan, over: Option<isize>) {
    let mut low: Option<usize> = None;
    for a in 0..3 {
        for b in 0..4 {
            let x = body.left + (body.right - body.left) * a / 2;
            let y = body.top + (body.bottom - body.top) * b / 3;
            let top = s.items.iter().position(|i| i.app && x >= i.r.left && x < i.r.right && y >= i.r.top && y < i.r.bottom);
            if let Some(i) = top { if s.items[i].hide { low = low.max(Some(i)); } }
        }
    }
    match low {
        None => { if !topmost(id) { place(id, HWND_TOPMOST) } if let Some(o) = over { under(id, o); } }
        Some(i) => {
            let ok = s.items.iter().position(|q| q.id == id)
                .map_or(false, |p| p > i && !s.items[i + 1..p].iter().any(|q| q.app && !q.hide && hits(&q.r, &body)));
            if !ok || topmost(id) { place(id, h(s.items[i].id)); }
        }
    }
}

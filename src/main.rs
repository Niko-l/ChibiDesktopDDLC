#![cfg_attr(not(test), windows_subsystem = "windows")]
mod config; mod desktop; mod lang; mod pet; mod sprite;

use config::{Config, Mode};
use lang::Text;
use pet::{Act, Pet, Rng, Win, World};
use std::{cell::RefCell, mem::{size_of, zeroed}, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, ProcessStatus::EmptyWorkingSet, Registry::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON}, Shell::*, WindowsAndMessaging::*}};

const TITLES: [&str; 4] = ["Sayori", "Natsuki", "Yuri", "Monika"];
const SIZES: [u32; 4] = [120, 170, 210, 250];
const SPEEDS: [u32; 3] = [60, 100, 170];
const WM_TRAY: u32 = WM_APP + 1;

const ID_CHAR: usize = 100;
const ID_ALL: usize = 110;
const ID_MODE: usize = 200;
const ID_SIZE: usize = 300;
const ID_SPEED: usize = 320;
const ID_PAUSE: usize = 400;
const ID_MAX: usize = 401;
const ID_AUTO: usize = 410;
const ID_LANG: usize = 500;
const ID_ABOUT: usize = 900;
const ID_EXIT: usize = 999;
const ID_APP: usize = 1000;
struct Body { hwnd: isize, dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u8, fr: sprite::Frames, pet: Pet, shown: (usize, bool), pos: (i32, i32) }

/// Натиснута мишка на чібі. off: відстань від курсора до ніг.
struct Grab { hwnd: isize, start: POINT, off: (f32, f32), moved: bool }

fn cursor() -> POINT { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); } p }

/// Де був курсор у момент натискання (навіть якщо повідомлення оброблено пізніше).
fn pressed_at() -> POINT { let v = unsafe { GetMessagePos() }; POINT { x: v as u16 as i16 as i32, y: (v >> 16) as u16 as i16 as i32 } }

/// Кнопки можуть бути помінені місцями, тому перевіряємо обидві.
fn button_down() -> bool { unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 } }

struct App {
    grab: Option<Grab>,
    cfg: Config, main: isize, icon: HICON, bodies: Vec<Body>, scan: desktop::Scan, world: World, rng: Rng,
    last: Instant, scan_at: Option<Instant>, sleeping: bool, period: u32, menu_apps: Vec<String>, taskbar_msg: u32, scale: f32,
}
thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

impl Body {
    fn new(ch: usize, x: f32, y: f32, size: f32) -> Body {
        let fr = sprite::frames(ch, size);
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide("ChibiPet").as_ptr(), wide(TITLES[ch]).as_ptr(),
                WS_POPUP, 0, 0, fr.w as i32, fr.h as i32, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let dc = CreateCompatibleDC(null_mut());
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: fr.w as i32, biHeight: -(fr.h as i32),
                biPlanes: 1, biBitCount: 32, ..zeroed() };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bmp);
            Body { hwnd: hwnd as isize, dc, bmp, old, bits: bits as *mut u8, fr, pet: Pet::new(ch, x, y, size), shown: (99, false), pos: (i32::MIN, 0) }
        }
    }
    fn draw(&mut self) {
        let p = &self.pet;
        let pos = ((p.x - self.fr.ax).round() as i32, (p.y - p.lift - self.fr.foot).round() as i32);
        let look = (p.frame, p.flip);
        unsafe {
            if look != self.shown && !self.bits.is_null() {
                let (w, n) = (self.fr.w, self.fr.w * self.fr.h * 4);
                let dst = std::slice::from_raw_parts_mut(self.bits, n);
                let src = &self.fr.f[p.frame];
                if p.flip {
                    for (d, s) in dst.chunks_exact_mut(w * 4).zip(src.chunks_exact(w * 4)) {
                        for (a, b) in d.chunks_exact_mut(4).zip(s.chunks_exact(4).rev()) { a.copy_from_slice(b); }
                    }
                } else { dst.copy_from_slice(src); }
                let (pt, sz, zero) = (POINT { x: pos.0, y: pos.1 }, SIZE { cx: w as i32, cy: self.fr.h as i32 }, POINT { x: 0, y: 0 });
                let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                UpdateLayeredWindow(self.hwnd as HWND, null_mut(), &pt, &sz, self.dc, &zero, 0, &bf, ULW_ALPHA);
                self.shown = look;
            } else if pos != self.pos {
                SetWindowPos(self.hwnd as HWND, null_mut(), pos.0, pos.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING);
            }
        }
        self.pos = pos;
    }
    fn body_rect(&self) -> RECT {
        let (s, p) = (self.pet.size, &self.pet);
        let y = p.y - p.lift;
        RECT { left: (p.x - s * 0.33) as i32, right: (p.x + s * 0.33) as i32, top: (y - s * 0.95) as i32, bottom: (y - 10.0) as i32 }
    }
}
impl Drop for Body {
    fn drop(&mut self) { unsafe { DestroyWindow(self.hwnd as HWND); SelectObject(self.dc, self.old); DeleteObject(self.bmp); DeleteDC(self.dc); } }
}

impl App {
    fn text(&self) -> &'static Text { self.cfg.lang.text() }
    fn size(&self) -> f32 { self.cfg.size as f32 * self.scale }

    /// Приводить вікна чібі у відповідність до налаштувань.
    fn sync(&mut self) {
        let size = self.size();
        let cfg = &self.cfg;
        self.bodies.retain(|b| cfg.chars[b.pet.ch] && b.pet.size == size);
        for ch in 0..4 {
            if !self.cfg.chars[ch] || self.sleeping || self.bodies.iter().any(|b| b.pet.ch == ch) { continue; }
            let x = self.rng.range(self.world.l + size, self.world.r - size);
            let y = if self.cfg.mode == Mode::Panel { self.world.b } else { self.rng.range(self.world.t + size, self.world.b) };
            let mut b = Body::new(ch, x, y, size);
            b.draw();
            unsafe { ShowWindow(b.hwnd as HWND, SW_SHOWNOACTIVATE); }
            self.bodies.push(b);
        }
        self.scan_at = None;
    }

    fn sleep(&mut self, on: bool) {
        if on == self.sleeping { return; }
        self.sleeping = on;
        if on {
            self.bodies.clear();
            self.world.wins = Vec::new();
            unsafe { EmptyWorkingSet(GetCurrentProcess()); }
        } else { self.sync(); }
    }

    fn rescan(&mut self) {
        let ids: Vec<isize> = self.bodies.iter().map(|b| b.hwnd).collect();
        let full = self.cfg.pause_fullscreen && desktop::fullscreen();
        if !full && (!self.sleeping || self.cfg.hide_maximized) { self.scan.update(&ids, &self.cfg.hide); }
        let was = self.sleeping;
        self.sleep(full || self.cfg.hide_maximized && self.scan.maximized);
        let a = desktop::work_area();
        if a.right > a.left { (self.world.l, self.world.t, self.world.r, self.world.b) = (a.left as f32, a.top as f32, a.right as f32, a.bottom as f32); }
        (self.world.vl, self.world.vr) = desktop::sides();
        self.world.mode = self.cfg.mode;
        if self.sleeping { return; }
        if was { // щойно прокинулись: вікна чібі створено наново
            let ids: Vec<isize> = self.bodies.iter().map(|b| b.hwnd).collect();
            self.scan.update(&ids, &self.cfg.hide);
        }
        self.world.wins.clear();
        if self.cfg.mode == Mode::Panel {
            self.world.wins.extend(self.scan.items.iter().filter(|i| i.app).map(|i| Win { id: i.id, l: i.r.left as f32, t: i.r.top as f32,
                r: i.r.right as f32, b: i.r.bottom as f32, platform: i.platform }));
        }
        for b in &self.bodies {
            if matches!(b.pet.act, Act::Drag | Act::Exit { .. }) { continue; }
            if self.cfg.mode == Mode::Desktop { desktop::order_desktop(b.hwnd, &self.scan) } else { desktop::order_panel(b.hwnd, b.body_rect(), &self.scan) }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        if self.scan_at.map_or(true, |t| (now - t).as_millis() >= if self.cfg.mode == Mode::Panel { 100 } else { 250 }) {
            self.rescan();
            self.scan_at = Some(now);
        }
        // Запобіжник: якщо кнопку вже відпущено, а повідомлення загубилося, чібі не лишається «в руці».
        if self.grab.is_some() && !button_down() { self.drop_pet(); }
        let held = self.grab.as_ref().map(|g| g.hwnd);
        for b in &mut self.bodies { if b.pet.act == Act::Drag && Some(b.hwnd) != held { b.pet.release(0.0, &self.world); } }
        let (mut busy, mut walking) = (false, false);
        // Вікна, на яких стоять чібі, відстежуємо щокадру, щоб їхати разом із ними.
        for b in &self.bodies {
            let id = match b.pet.act { Act::Leap { to, .. } => to, _ => b.pet.on };
            let Some(id) = id else { continue };
            let gone = unsafe { IsWindowVisible(id as HWND) == 0 || IsIconic(id as HWND) != 0 || IsZoomed(id as HWND) != 0 };
            if gone { self.world.wins.retain(|w| w.id != id); continue; }
            if let (Some(r), Some(w)) = (desktop::bounds(id), self.world.wins.iter_mut().find(|w| w.id == id)) {
                let n = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
                if (w.l, w.t, w.r, w.b) != n { (w.l, w.t, w.r, w.b) = n; busy = true; }
            }
        }
        for b in &mut self.bodies {
            b.pet.step(dt, &self.world, &mut self.rng, self.cfg.speed as f32 / 100.0);
            b.draw();
            // Спокійній ходьбі досить ~30 кадрів/с, стрибкам і бігу потрібно ~60.
            match b.pet.act { Act::Idle { .. } => {}, Act::Walk { run, .. } if run < 1.5 => walking = true, _ => busy = true }
        }
        // Вимикаємо персонажа лише тоді, коли його вже зовсім не видно.
        let (w, cfg) = (&self.world, &mut self.cfg);
        let before = self.bodies.len();
        self.bodies.retain(|b| { let gone = b.pet.gone(b.fr.ax, w); if gone { cfg.chars[b.pet.ch] = false; } !gone });
        if self.bodies.len() != before { self.cfg.save(); }
        self.timer(if self.sleeping { 700 } else if self.bodies.is_empty() { 500 } else if busy { 15 } else if walking { 30 } else { 50 });
    }

    fn press(&mut self, h: isize) {
        self.drop_pet(); // попереднє перетягування могло не завершитися
        self.grab = Some(Grab { hwnd: h, start: pressed_at(), off: (0.0, 0.0), moved: false });
    }
    fn drag(&mut self) {
        let c = cursor();
        let Some(g) = &mut self.grab else { return };
        let Some(b) = self.bodies.iter_mut().find(|b| b.hwnd == g.hwnd) else { self.grab = None; return };
        if !g.moved {
            if ((c.x - g.start.x) as f32).hypot((c.y - g.start.y) as f32) < 6.0 * self.scale { return; }
            g.moved = true;
            b.pet.grab();
            g.off = (b.pet.x - g.start.x as f32, b.pet.y - g.start.y as f32);
            desktop::raise(b.hwnd);
        }
        (b.pet.x, b.pet.y) = (c.x as f32 + g.off.0, c.y as f32 + g.off.1);
        b.draw();
    }
    /// Відпустили: без руху це клік (стрибок), після руху чібі падає, лишається або виїжджає за край.
    fn drop_pet(&mut self) {
        let Some(g) = self.grab.take() else { return };
        let Some(b) = self.bodies.iter_mut().find(|b| b.hwnd == g.hwnd) else { return };
        if g.moved {
            let x = cursor().x as f32;
            let edge = if x <= self.world.vl + 2.0 { -1.0 } else if x >= self.world.vr - 3.0 { 1.0 } else { 0.0 };
            b.pet.release(edge, &self.world);
            self.scan_at = None;
        } else { b.pet.jump(); }
        self.timer(15);
    }

    fn timer(&mut self, ms: u32) {
        if ms != self.period { self.period = ms; unsafe { SetTimer(self.main as HWND, 1, ms, None); } }
    }

    fn tray(&self, action: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let mut n: NOTIFYICONDATAW = zeroed();
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.main as HWND; n.uID = 1;
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = WM_TRAY; n.hIcon = self.icon;
            for (d, s) in n.szTip.iter_mut().zip(wide(self.text().tip)) { *d = s; }
            Shell_NotifyIconW(action, &n);
        }
    }

    fn command(&mut self, id: usize) {
        match id {
            _ if id >= ID_APP => if let Some(a) = self.menu_apps.get(id - ID_APP).cloned() {
                if let Some(i) = self.cfg.hide.iter().position(|x| *x == a) { self.cfg.hide.remove(i); } else { self.cfg.hide.push(a); }
            },
            ID_ALL => { let v = !self.cfg.chars.iter().all(|&c| c); self.cfg.chars = [v; 4]; }
            ID_PAUSE => self.cfg.pause_fullscreen ^= true,
            ID_MAX => self.cfg.hide_maximized ^= true,
            ID_AUTO => { set_autostart(!autostart()); return; }
            _ if (ID_CHAR..ID_CHAR + 4).contains(&id) => self.cfg.chars[id - ID_CHAR] ^= true,
            _ if (ID_MODE..ID_MODE + 2).contains(&id) => self.cfg.mode = if id == ID_MODE { Mode::Desktop } else { Mode::Panel },
            _ if (ID_SIZE..ID_SIZE + SIZES.len()).contains(&id) => self.cfg.size = SIZES[id - ID_SIZE],
            _ if (ID_LANG..ID_LANG + 4).contains(&id) => { self.cfg.lang = lang::ALL[id - ID_LANG].0; self.cfg.save(); self.tray(NIM_MODIFY); return; }
            _ if (ID_SPEED..ID_SPEED + SPEEDS.len()).contains(&id) => self.cfg.speed = SPEEDS[id - ID_SPEED],
            _ => return,
        }
        self.cfg.save();
        self.world.mode = self.cfg.mode;
        self.sync();
    }

    unsafe fn menu(&mut self) -> HMENU {
        let add = |m: HMENU, id: usize, t: &str, on: bool| { AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, id, wide(t).as_ptr()); };
        let sep = |m: HMENU| { AppendMenuW(m, MF_SEPARATOR, 0, null()); };
        let sub = |m: HMENU, s: HMENU, t: &str| { AppendMenuW(m, MF_POPUP, s as usize, wide(t).as_ptr()); };
        let (c, tx) = (self.cfg.clone(), self.text());
        let m = CreatePopupMenu();
        let s = CreatePopupMenu();
        for i in 0..4 { add(s, ID_CHAR + i, tx.names[i], c.chars[i]); }
        sep(s); add(s, ID_ALL, tx.all, c.chars.iter().all(|&x| x));
        sub(m, s, tx.chars);
        let s = CreatePopupMenu();
        add(s, ID_MODE, tx.desktop, c.mode == Mode::Desktop);
        add(s, ID_MODE + 1, tx.panel, c.mode == Mode::Panel);
        sub(m, s, tx.place);
        let s = CreatePopupMenu();
        AppendMenuW(s, MF_STRING | MF_GRAYED, 0, wide(tx.hide_note).as_ptr());
        sep(s);
        if self.sleeping || self.scan.items.is_empty() { self.scan.update(&[], &c.hide); }
        let mut apps = c.hide.clone();
        for a in self.scan.apps() { if !apps.contains(&a) { apps.push(a); } }
        apps.sort_by_key(|a| (a != "explorer.exe", a.clone()));
        for (i, a) in apps.iter().enumerate() {
            let t = if a == "explorer.exe" { tx.explorer } else { a.trim_end_matches(".exe") };
            add(s, ID_APP + i, &t.replace('&', "&&"), c.hide.contains(a));
        }
        self.menu_apps = apps;
        sub(m, s, tx.hide);
        sep(m);
        let s = CreatePopupMenu();
        for i in 0..4 { add(s, ID_SIZE + i, tx.sizes[i], c.size == SIZES[i]); }
        sub(m, s, tx.size);
        let s = CreatePopupMenu();
        for i in 0..3 { add(s, ID_SPEED + i, tx.speeds[i], c.speed == SPEEDS[i]); }
        sub(m, s, tx.speed);
        let s = CreatePopupMenu();
        for (i, l) in lang::ALL.iter().enumerate() { add(s, ID_LANG + i, l.2, c.lang == l.0); }
        sub(m, s, tx.language);
        sep(m);
        add(m, ID_PAUSE, tx.pause, c.pause_fullscreen);
        add(m, ID_MAX, tx.maximized, c.hide_maximized);
        add(m, ID_AUTO, tx.auto, autostart());
        sep(m);
        add(m, ID_ABOUT, tx.about, false);
        add(m, ID_EXIT, tx.exit, false);
        m
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiDesktop").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
fn set_autostart(on: bool) {
    unsafe {
        if on {
            let v = wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiDesktop").as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
        } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiDesktop").as_ptr()); }
    }
}

unsafe extern "system" fn pet_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            with(|a| a.press(h as isize));
            SetCapture(h);
            0
        }
        WM_MOUSEMOVE => { if w & 1 != 0 { with(|a| a.drag()); } 0 }
        WM_LBUTTONUP => { with(|a| { a.drag(); a.drop_pet(); }); ReleaseCapture(); 0 }
        WM_CAPTURECHANGED => { with(|a| a.drop_pet()); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn main_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => { with(|a| a.tick()); 0 }
        WM_TRAY => {
            if l as u32 == WM_RBUTTONUP || l as u32 == WM_LBUTTONUP {
                if let Some(menu) = with(|a| a.menu()) {
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    SetForegroundWindow(h);
                    TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, 0, h, null());
                    PostMessageW(h, WM_NULL, 0, 0);
                    DestroyMenu(menu);
                }
            }
            0
        }
        WM_COMMAND => {
            match w & 0xffff {
                ID_EXIT => { DestroyWindow(h); }
                ID_ABOUT => if let Some(tx) = with(|a| a.text()) {
                    let s = format!("ChibiDesktopDDLC {}\n\n{}\nhttps://ddlc.moe", env!("CARGO_PKG_VERSION"), tx.about_text);
                    MessageBoxW(h, wide(&s).as_ptr(), wide(tx.about).as_ptr(), MB_OK | MB_ICONINFORMATION);
                },
                id => { with(|a| a.command(id)); }
            }
            0
        }
        WM_DESTROY => {
            let app = APP.with(|a| a.borrow_mut().take());
            if let Some(a) = app { a.tray(NIM_DELETE); }
            PostQuitMessage(0);
            0
        }
        _ => {
            with(|a| if m == a.taskbar_msg { a.tray(NIM_ADD); });
            DefWindowProcW(h, m, w, l)
        }
    }
}

fn main() {
    unsafe {
        CreateMutexW(null(), 0, wide("ChibiDesktop.SingleInstance").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(null());
        for (n, f) in [("ChibiPet", pet_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), ("ChibiMain", main_proc)] {
            let name = wide(n);
            let mut c: WNDCLASSW = zeroed();
            c.lpfnWndProc = Some(f); c.hInstance = inst; c.lpszClassName = name.as_ptr();
            c.hCursor = LoadCursorW(null_mut(), if n == "ChibiPet" { IDC_HAND } else { IDC_ARROW });
            RegisterClassW(&c);
        }
        let main = CreateWindowExW(0, wide("ChibiMain").as_ptr(), wide("ChibiDesktop").as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        let (w, h, mut px) = sprite::decode(sprite::TRAY);
        // Для іконки потрібна звичайна (не домножена) альфа.
        for p in px.chunks_exact_mut(4) { let a = p[3].max(1) as u32; for n in 0..3 { p[n] = (p[n] as u32 * 255 / a).min(255) as u8; } }
        let icon = CreateIcon(inst, w as i32, h as i32, 1, 32, vec![0u8; w * h / 8].as_ptr(), px.as_ptr());
        let a = desktop::work_area();
        let cfg = Config::load();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let app = App {
            world: World { mode: cfg.mode, vl: desktop::sides().0, vr: desktop::sides().1, l: a.left as f32, t: a.top as f32, r: a.right as f32, b: a.bottom as f32, wins: vec![] },
            grab: None, cfg, main: main as isize, icon, bodies: vec![], scan: Default::default(), rng: Rng(seed), last: Instant::now(), scan_at: None,
            sleeping: false, period: 0, menu_apps: vec![], taskbar_msg: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            scale: GetDpiForSystem() as f32 / 96.0,
        };
        APP.with(|g| *g.borrow_mut() = Some(app));
        with(|a| { a.tray(NIM_ADD); a.sync(); a.timer(15); });
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
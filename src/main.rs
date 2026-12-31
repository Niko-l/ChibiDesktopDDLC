#![cfg_attr(not(test), windows_subsystem = "windows")]
mod config; mod desktop; mod game; mod hud; mod lang; mod overlay; mod pet; mod snow; mod sprite; mod update;

use config::{Config, Mode};
use desktop::Mon;
use game::Game;
use hud::Hud;
use overlay::Overlay;
use pet::{Act, Pet, Rng, Win, World};
use snow::{Field, Mask};
use std::{cell::RefCell, mem::{size_of, zeroed}, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, ProcessStatus::EmptyWorkingSet, Registry::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON}, Shell::*, WindowsAndMessaging::*}};

const TITLES: [&str; 4] = ["Sayori", "Natsuki", "Yuri", "Monika"];
const SIZES: [u32; 4] = [120, 170, 210, 250];
const SPEEDS: [u32; 3] = [60, 100, 170];
const WM_TRAY: u32 = WM_APP + 1;

const ID_PLAY: usize = 50;
const ID_CLEAR: usize = 51;
const ID_CASUAL: usize = 52;
const ID_CHAR: usize = 100;
const ID_SNOW: usize = 200;
const ID_MODE: usize = 210;
const ID_SIZE: usize = 300;
const ID_SPEED: usize = 320;
const ID_PAUSE: usize = 400;
const ID_MAX: usize = 401;
const ID_AUTO: usize = 410;
const ID_UPDATE: usize = 411;
const ID_ALL: usize = 110;
const ID_LANG: usize = 500;
const ID_ABOUT: usize = 900;
const ID_EXIT: usize = 999;
const ID_MON: usize = 1000;
const ID_APP: usize = 2000;

struct Body { hwnd: isize, dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u8, fr: sprite::Frames, pet: Pet, shown: (usize, bool), pos: (i32, i32), bury: f32 }

/// Натиснута мишка на чібі. off: відстань від курсора до ніг.
struct Grab { hwnd: isize, start: POINT, off: (f32, f32), moved: bool }

/// Монітор зі снігом. Без layer (повноекранна програма, збій відео) сніг лише чекає.
struct Stage { mon: Mon, field: Field, layer: Option<Overlay>, clean: bool }

fn cursor() -> POINT { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); } p }
/// Де був курсор у момент натискання (навіть якщо повідомлення оброблено пізніше).
fn pressed_at() -> POINT { let v = unsafe { GetMessagePos() }; POINT { x: v as u16 as i16 as i32, y: (v >> 16) as u16 as i16 as i32 } }
/// Кнопки можуть бути помінені місцями, тому перевіряємо обидві.
fn button_down() -> bool { unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 } }

struct App {
    front: Vec<isize>, grab: Option<Grab>, cfg: Config, main: isize, icon: HICON, bodies: Vec<Body>, stages: Vec<Stage>, mons: Vec<Mon>, world: World, rng: Rng,
    scan: desktop::Scan, menu_apps: Vec<String>, game: Game, hud: Option<Hud>, result: f32, last: Instant, scan_at: Option<Instant>, retry_at: Option<Instant>, sleeping: bool, period: u32, taskbar_msg: u32, scale: f32,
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
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, wide("ChibiSnowPet").as_ptr(), wide(TITLES[ch]).as_ptr(),
                WS_POPUP, 0, 0, fr.w as i32, fr.h as i32, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let dc = CreateCompatibleDC(null_mut());
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: fr.w as i32, biHeight: -(fr.h as i32),
                biPlanes: 1, biBitCount: 32, ..zeroed() };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bmp);
            Body { hwnd: hwnd as isize, dc, bmp, old, bits: bits as *mut u8, fr, pet: Pet::new(ch, x, y, size), shown: (99, false), pos: (i32::MIN, 0), bury: 0.0 }
        }
    }
    fn draw(&mut self) {
        let p = &self.pet;
        let pos = ((p.x - self.fr.ax).round() as i32, (p.y - p.lift - self.bury - self.fr.foot).round() as i32);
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
    fn mask(&self) -> Mask<'_> {
        Mask { ch: self.pet.ch, lean: sprite::lean(self.pet.frame, self.pet.size, self.pet.flip), on: self.pet.grounded().then(|| self.pet.on.unwrap_or(0)), x: self.pos.0, y: self.pos.1, w: self.fr.w, h: self.fr.h, flip: self.pet.flip, px: &self.fr.f[self.pet.frame] }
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
    fn text(&self) -> &'static lang::Text { self.cfg.lang.text() }
    fn size(&self) -> f32 { self.cfg.size as f32 * self.scale }

    /// Під час бою всі на панелі й вікнах, бо під вікнами його не було б видно.
    fn mode(&self) -> Mode { if self.game.on { Mode::Panel } else { self.cfg.mode } }

    fn sync_pets(&mut self) {
        let size = self.size();
        let cfg = &self.cfg;
        self.bodies.retain(|b| cfg.chars[b.pet.ch] && b.pet.size == size);
        for ch in 0..4 {
            if !self.cfg.chars[ch] || self.sleeping || self.bodies.iter().any(|b| b.pet.ch == ch) { continue; }
            let x = self.rng.range(self.world.l + size, self.world.r - size);
            let y = if self.mode() == Mode::Panel { self.world.b } else { self.rng.range(self.world.t + size, self.world.b) };
            let mut b = Body::new(ch, x, y, size);
            b.draw();
            unsafe { ShowWindow(b.hwnd as HWND, SW_SHOWNOACTIVATE); }
            self.bodies.push(b);
        }
        self.scan_at = None;
    }

    /// Монітори могли під'єднати, від'єднати чи змінити; незмінні зберігають свій сніг.
    fn sync_stages(&mut self) {
        let mons = desktop::monitors();
        if mons.is_empty() { return; }
        let mut on: Vec<Mon> = mons.iter().filter(|m| !self.cfg.off.contains(&m.name)).cloned().collect();
        if on.is_empty() { on.push(mons[0].clone()); }
        self.mons = mons;
        self.stages.retain(|s| on.iter().any(|m| m.name == s.mon.name && m.r == s.mon.r));
        for m in &on {
            if let Some(s) = self.stages.iter_mut().find(|s| s.mon.name == m.name) {
                if s.mon.work != m.work { s.field.set_floor(m.work[3] as f32); s.mon = m.clone(); }
                continue;
            }
            let r = m.r.map(|v| v as f32);
            let p = (3.0 * self.scale).round().max(2.0);
            let field = Field::new(r[0], r[1], r[2], r[3], m.work[3] as f32, p, (self.rng.f() * 1e9) as u64);
            self.stages.push(Stage { mon: m.clone(), field, layer: None, clean: false });
        }
        self.stages.sort_by_key(|s| on.iter().position(|m| m.name == s.mon.name));
        // Чібі живуть на першому з увімкнених моніторів.
        let a = on[0].work.map(|v| v as f32);
        (self.world.l, self.world.t, self.world.r, self.world.b) = (a[0], a[1], a[2], a[3]);
        (self.world.vl, self.world.vr) = desktop::sides();
        let now = Instant::now();
        if self.sleeping || self.retry_at.map_or(false, |t| now < t) { return; }
        for s in self.stages.iter_mut().filter(|s| s.layer.is_none()) {
            match Overlay::new(s.mon.r, s.field.w, s.field.h, s.field.p) {
                Ok(o) => { s.layer = Some(o); s.clean = false; self.retry_at = None; }
                Err(_) => self.retry_at = Some(now + std::time::Duration::from_secs(3)),
            }
        }
    }

    fn sleep(&mut self, on: bool) {
        if on == self.sleeping { return; }
        self.sleeping = on;
        if on {
            self.game.stop();
            self.hud = None;
            self.bodies.clear();
            for s in &mut self.stages { s.layer = None; }
            unsafe { EmptyWorkingSet(GetCurrentProcess()); }
        }
    }

    fn rescan(&mut self) {
        let full = self.cfg.pause_fullscreen && desktop::fullscreen();
        self.sync_stages();
        let home = (((self.world.l + self.world.r) / 2.0) as i32, ((self.world.t + self.world.b) / 2.0) as i32);
        let ids: Vec<isize> = self.bodies.iter().map(|b| b.hwnd).collect();
        if !full && (!self.sleeping || self.cfg.hide_maximized) { self.scan.update(&ids, &self.cfg.hide, home); }
        let was = self.sleeping;
        self.sleep(full || self.cfg.hide_maximized && self.scan.maximized);
        self.world.mode = self.mode();
        if self.sleeping { return; }
        if was { // щойно прокинулись: шари й вікна чібі створюємо наново
            self.sync_stages();
            self.sync_pets();
            let ids: Vec<isize> = self.bodies.iter().map(|b| b.hwnd).collect();
            self.scan.update(&ids, &self.cfg.hide, home);
        }
        self.world.wins.clear();
        self.world.wins.extend(self.scan.items.iter().filter(|i| i.app).map(|i| Win { id: i.id, l: i.r.left as f32, t: i.r.top as f32, r: i.r.right as f32, b: i.r.bottom as f32, platform: i.platform }));
        for s in &self.stages { if let Some(o) = &s.layer { if !desktop::topmost(o.hwnd) { desktop::raise(o.hwnd); } } }
        let over = self.stages.first().and_then(|s| s.layer.as_ref()).map(|o| o.hwnd);
        for b in &self.bodies {
            if matches!(b.pet.act, Act::Drag | Act::Exit { .. }) { continue; }
            if self.world.mode == Mode::Desktop { desktop::order_desktop(b.hwnd, &self.scan) } else { desktop::order_panel(b.hwnd, b.body_rect(), &self.scan, over) }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        if self.scan_at.map_or(true, |t| (now - t).as_millis() >= 100) { self.rescan(); self.scan_at = Some(now); }
        if self.sleeping { self.timer(700); return; }
        // Запобіжник: якщо кнопку вже відпущено, а повідомлення загубилося, чібі не лишається «в руці».
        if self.grab.is_some() && !button_down() { self.drop_pet(); }
        let held = self.grab.as_ref().map(|g| g.hwnd);
        for b in &mut self.bodies { if b.pet.act == Act::Drag && Some(b.hwnd) != held { b.pet.release(0.0, &self.world); } }
        let mut busy = self.grab.is_some();
        // Межі вікон оновлюємо щокадру, щоб сніг і чібі їхали разом із ними.
        self.world.wins.retain_mut(|w| {
            if !w.platform { return true; }
            if desktop::gone(w.id) { busy = true; return false; }
            if let Some(r) = desktop::bounds(w.id) {
                let n = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
                if (w.l, w.t, w.r, w.b) != n { (w.l, w.t, w.r, w.b) = n; busy = true; }
            }
            true
        });
        let wins = &self.world.wins;
        if let Some(v) = desktop::active(|id| wins.iter().any(|w| w.id == id)) { if v != self.front { self.front = v; busy = true; } }
        for b in &mut self.bodies {
            let air = !b.pet.grounded();
            b.pet.step(dt, &self.world, &mut self.rng, self.cfg.speed as f32 / 100.0 * if self.game.on { 1.4 } else { 1.0 });
            let ground = b.pet.grounded() && self.world.mode == Mode::Panel;
            let (on, x, half) = (b.pet.on, b.pet.x, b.pet.size * 0.12);
            let mut goal = 0.0;
            if let (true, Some(s)) = (ground, self.stages.first_mut()) {
                if air { s.field.press(on, x, half * 1.6, 0.7); s.field.burst(x, b.pet.y - 6.0, 8, 40.0); }
                else if matches!(b.pet.act, Act::Walk { .. }) { s.field.press(on, x, half, 1.0 - dt * 1.2); }
                goal = s.field.depth(on, x, half) * 0.5;
            }
            b.bury += (goal - b.bury) * (dt * 12.0).min(1.0);
            match b.pet.act { Act::Idle { .. } | Act::Walk { .. } => {} _ => busy = true }
        }
        let mut puffs = Vec::new();
        let mut snowy = [false; 4];
        if let (true, true, Some(s)) = (self.cfg.casual, self.world.mode == Mode::Panel, self.stages.first()) {
            for b in &self.bodies { snowy[b.pet.ch] = b.pet.grounded() && s.field.depth(b.pet.on, b.pet.x, b.pet.size * 0.12) >= s.field.p * 2.0; }
        }
        let ended = {
            let mut pets: Vec<&mut Pet> = self.bodies.iter_mut().map(|b| &mut b.pet).collect();
            self.game.step(dt, &mut pets, &self.world, &mut self.rng, &mut puffs, snowy)
        };
        for b in &mut self.bodies { b.draw(); }
        let fx = self.game.fx(&self.bodies.iter().map(|b| (&b.pet, b.bury)).collect::<Vec<_>>());
        // Вимикаємо персонажа лише тоді, коли його вже зовсім не видно.
        let (w, cfg) = (&self.world, &mut self.cfg);
        let before = self.bodies.len();
        self.bodies.retain(|b| { let gone = b.pet.gone(b.fr.ax, w); if gone { cfg.chars[b.pet.ch] = false; } !gone });
        if self.bodies.len() != before { self.cfg.save(); }
        if self.game.on && self.bodies.len() < 2 { self.game.stop(); self.hud = None; }
        if ended { self.finish(); }
        self.scoreboard(dt);
        busy |= self.game.busy();

        let mut snowing = false;
        for (i, s) in self.stages.iter_mut().enumerate() {
            s.field.set_level(self.cfg.snow);
            s.field.front.clone_from(&self.front);
            s.field.sync(&self.world.wins, desktop::gone);
            for &(x, y, n, f) in puffs.iter().filter(|q| { let r = s.mon.r; q.0 >= r[0] as f32 && q.0 < r[2] as f32 && q.1 >= r[1] as f32 && q.1 < r[3] as f32 }) { s.field.burst(x, y, n, f); }
            // Шапки лише в тих, кого видно: не під вікнами й не за програмами, за якими чібі ховаються.
            let heads: Vec<Mask> = self.bodies.iter().filter(|b| i == 0 && self.world.mode == Mode::Panel && desktop::topmost(b.hwnd)).map(|b| b.mask()).collect();
            s.field.heads(&heads);
            s.field.step(dt);
            if i == 0 { for b in &mut self.bodies { snow::snowed(&mut b.pet, &mut s.field, dt); } }
            let still = s.field.quiet() && fx.is_empty() && !busy;
            snowing |= !s.field.quiet();
            // Нерухомий кадр повторно не малюємо (крім першого після руху).
            if still && s.clean { continue; }
            s.clean = still && self.bodies.iter().all(|b| !matches!(b.pet.act, Act::Walk { .. }));
            if let Some(o) = &s.layer {
                let masks: Vec<Mask> = self.bodies.iter().filter(|_| self.world.mode == Mode::Panel).map(|b| b.mask()).collect();
                s.field.render(if i == 0 || !fx.is_empty() { &fx } else { &[] }, &masks);
                if o.show(&s.field.px).is_err() { s.layer = None; }
            }
        }
        self.timer(if busy { 15 } else if snowing || !self.bodies.is_empty() { 30 } else { 100 });
    }

    fn play(&mut self) {
        if self.game.on { self.game.stop(); self.hud = None; return; }
        if self.cfg.chars.iter().filter(|&&c| c).count() < 2 { self.cfg.chars = [true; 4]; self.cfg.save(); }
        self.result = 0.0;
        self.game.start(&mut self.rng);
        self.world.mode = Mode::Panel;
        self.sync_pets();
    }
    fn who(&self) -> Vec<(usize, u32)> {
        let mut v: Vec<_> = self.bodies.iter().map(|b| (b.pet.ch, self.game.score[b.pet.ch])).collect();
        v.sort(); v
    }
    fn board(&mut self, note: &str) {
        let (who, x, y, k) = (self.who(), (self.world.l + self.world.r) as i32 / 2, self.world.t as i32, self.scale);
        self.hud.get_or_insert_with(|| Hud::new(k)).show(&who, note, x, y);
    }
    fn finish(&mut self) {
        let (tx, win) = (self.text(), self.game.winners());
        let mut note = match win[..] { [c] => format!("{}: {}", tx.winner, tx.names[c]), _ => tx.draw.to_string() };
        if let Some(&c) = win.first() {
            let n = self.game.score[c];
            if self.cfg.best.map_or(true, |b| n > b.1) { self.cfg.best = Some((c, n)); self.cfg.save(); note += " · "; note += tx.record; }
        }
        self.board(&note);
        self.result = 7.0;
    }
    fn scoreboard(&mut self, dt: f32) {
        if self.game.on {
            let s = self.game.left.ceil() as u32;
            self.board(&format!("{}:{:02}", s / 60, s % 60));
        } else if self.hud.is_some() {
            self.result -= dt;
            if self.result <= 0.0 { self.hud = None; }
        }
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
            b.pet.y -= b.bury; b.bury = 0.0;
            b.pet.grab();
            g.off = (b.pet.x - g.start.x as f32, b.pet.y - g.start.y as f32);
            desktop::raise(b.hwnd);
        }
        (b.pet.x, b.pet.y) = (c.x as f32 + g.off.0, c.y as f32 + g.off.1);
        b.draw();
    }
    /// Відпустили: без руху це клік (стрибок), після руху чібі падає або виїжджає за край.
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
            ID_PLAY => { self.play(); return; }
            ID_CLEAR => { for s in &mut self.stages { s.field.clear(); } return; }
            _ if id >= ID_APP => if let Some(a) = self.menu_apps.get(id - ID_APP).cloned() {
                if let Some(i) = self.cfg.hide.iter().position(|x| *x == a) { self.cfg.hide.remove(i); } else { self.cfg.hide.push(a); }
                self.scan_at = None;
            },
            ID_ALL => { let v = !self.cfg.chars.iter().all(|&c| c); self.cfg.chars = [v; 4]; self.sync_pets(); }
            ID_CASUAL => self.cfg.casual ^= true,
            ID_PAUSE => { self.cfg.pause_fullscreen ^= true; self.scan_at = None; }
            ID_MAX => { self.cfg.hide_maximized ^= true; self.scan_at = None; }
            ID_UPDATE => self.cfg.update ^= true,
            ID_AUTO => { set_autostart(!autostart()); return; }
            _ if (ID_MODE..ID_MODE + 2).contains(&id) => { self.cfg.mode = if id == ID_MODE { Mode::Desktop } else { Mode::Panel }; self.scan_at = None; }
            _ if (ID_SIZE..ID_SIZE + SIZES.len()).contains(&id) => { self.cfg.size = SIZES[id - ID_SIZE]; self.sync_pets(); }
            _ if (ID_SPEED..ID_SPEED + SPEEDS.len()).contains(&id) => self.cfg.speed = SPEEDS[id - ID_SPEED],
            _ if id >= ID_MON => {
                let Some(m) = self.mons.get(id - ID_MON) else { return };
                if let Some(i) = self.cfg.off.iter().position(|x| *x == m.name) { self.cfg.off.remove(i); }
                // Останній увімкнений монітор вимкнути не можна: для цього є «Снігопад: вимкнено».
                else if self.stages.len() > 1 { self.cfg.off.push(m.name.clone()); }
                self.scan_at = None;
            }
            _ if (ID_CHAR..ID_CHAR + 4).contains(&id) => { self.cfg.chars[id - ID_CHAR] ^= true; self.sync_pets(); }
            _ if (ID_SNOW..ID_SNOW + 4).contains(&id) => self.cfg.snow = id - ID_SNOW,
            _ if (ID_LANG..ID_LANG + 4).contains(&id) => { self.cfg.lang = lang::ALL[id - ID_LANG].0; self.tray(NIM_MODIFY); }
            _ => return,
        }
        self.cfg.save();
    }

    unsafe fn menu(&mut self) -> HMENU {
        let add = |m: HMENU, id: usize, t: &str, on: bool| { AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, id, wide(t).as_ptr()); };
        let sep = |m: HMENU| { AppendMenuW(m, MF_SEPARATOR, 0, null()); };
        let sub = |m: HMENU, s: HMENU, t: &str| { AppendMenuW(m, MF_POPUP, s as usize, wide(t).as_ptr()); };
        let (c, tx) = (self.cfg.clone(), self.text());
        let home = (((self.world.l + self.world.r) / 2.0) as i32, ((self.world.t + self.world.b) / 2.0) as i32);
        let m = CreatePopupMenu();
        add(m, ID_PLAY, if self.game.on { tx.stop } else { tx.play }, false);
        add(m, ID_CASUAL, tx.casual, c.casual);
        if let Some((ch, n)) = c.best { AppendMenuW(m, MF_STRING | MF_GRAYED, 0, wide(&format!("{}: {} · {n}", tx.best, tx.names[ch])).as_ptr()); }
        sep(m);
        let s = CreatePopupMenu();
        for i in 0..4 { add(s, ID_SNOW + i, tx.levels[i], c.snow == i); }
        CheckMenuRadioItem(s, ID_SNOW as u32, ID_SNOW as u32 + 3, (ID_SNOW + c.snow) as u32, MF_BYCOMMAND);
        sub(m, s, tx.snow);
        add(m, ID_CLEAR, tx.clear, false);
        let s = CreatePopupMenu();
        for (i, q) in self.mons.iter().enumerate() {
            let t = format!("{}. {}×{}{}", i + 1, q.r[2] - q.r[0], q.r[3] - q.r[1], if q.primary { format!(" ({})", tx.main) } else { String::new() });
            add(s, ID_MON + i, &t, self.stages.iter().any(|s| s.mon.name == q.name));
        }
        sub(m, s, tx.monitors);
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
        if self.sleeping || self.scan.items.is_empty() { self.scan.update(&[], &c.hide, home); }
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
        add(m, ID_UPDATE, tx.update, c.update);
        sep(m);
        add(m, ID_ABOUT, tx.about, false);
        add(m, ID_EXIT, tx.exit, false);
        m
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiSnow").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
fn set_autostart(on: bool) {
    unsafe {
        if on {
            let v = wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiSnow").as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
        } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("ChibiSnow").as_ptr()); }
    }
}

unsafe extern "system" fn pet_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => { with(|a| a.press(h as isize)); SetCapture(h); 0 }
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
                    let p = cursor();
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
                    let s = format!("ChibiSnow {}\n\n{}\nhttps://ddlc.moe", env!("CARGO_PKG_VERSION"), tx.about_text);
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
        CreateMutexW(null(), 0, wide(&format!("ChibiSnow.SingleInstance{}", std::env::var("CHIBISNOW_TEST").unwrap_or_default())).as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(null());
        for (n, f) in [("ChibiSnowPet", pet_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), ("ChibiSnowMain", main_proc), ("ChibiSnowLayer", DefWindowProcW)] {
            let name = wide(n);
            let mut c: WNDCLASSW = zeroed();
            c.lpfnWndProc = Some(f); c.hInstance = inst; c.lpszClassName = name.as_ptr();
            c.hCursor = LoadCursorW(null_mut(), if n == "ChibiSnowPet" { IDC_HAND } else { IDC_ARROW });
            RegisterClassW(&c);
        }
        let main = CreateWindowExW(0, wide("ChibiSnowMain").as_ptr(), wide("ChibiSnow").as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        let (w, h, mut px) = sprite::decode(sprite::TRAY);
        // Для іконки потрібна звичайна (не домножена) альфа.
        for p in px.chunks_exact_mut(4) { let a = p[3].max(1) as u32; for n in 0..3 { p[n] = (p[n] as u32 * 255 / a).min(255) as u8; } }
        let icon = CreateIcon(inst, w as i32, h as i32, 1, 32, vec![0u8; w * h / 8].as_ptr(), px.as_ptr());
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let app = App {
            scan: Default::default(), menu_apps: vec![], world: World { mode: Mode::Panel, vl: 0.0, vr: 0.0, l: 0.0, t: 0.0, r: 0.0, b: 0.0, wins: vec![] },
            front: vec![], grab: None, cfg: Config::load(), main: main as isize, icon, bodies: vec![], stages: vec![], mons: vec![], rng: Rng(seed), game: Game::default(), hud: None, result: 0.0,
            last: Instant::now(), scan_at: None, retry_at: None, sleeping: false, period: 0, taskbar_msg: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            scale: GetDpiForSystem() as f32 / 96.0,
        };
        update::start(app.cfg.update);
        APP.with(|g| *g.borrow_mut() = Some(app));
        with(|a| { a.tray(NIM_ADD); a.sync_stages(); a.sync_pets(); a.timer(15); });
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}

/// Складає кадр 1600x900 так, як його бачить користувач, і зберігає в PNG.
#[cfg(test)]
fn compose(path: &std::path::Path, f: &mut Field, fx: &[snow::Fx], pets: &[(Pet, f32)], fr: &[sprite::Frames], wins: &[Win], masked: bool) {
    let at = |p: &Pet, bury: f32| ((p.x - fr[p.ch].ax).round() as i32, (p.y - p.lift - bury - fr[p.ch].foot).round() as i32);
    let masks: Vec<Mask> = pets.iter().filter(|_| masked).map(|(p, b)| { let (q, o) = (&fr[p.ch], at(p, *b));
        Mask { ch: p.ch, lean: sprite::lean(p.frame, p.size, p.flip), on: p.grounded().then(|| p.on.unwrap_or(0)), x: o.0, y: o.1, w: q.w, h: q.h, flip: p.flip, px: &q.f[p.frame] } }).collect();
    f.render(fx, &masks);
    let mut out = vec![0u8; 1600 * 900 * 3];
    for y in 0..900 { for x in 0..1600 {
        let (sx, sy) = (x as f32, y as f32);
        let mut c: [u32; 3] = if sy >= 852.0 { [38, 28, 24] } else if let Some(w) = wins.iter().find(|w| sx >= w.l && sx < w.r && sy >= w.t && sy < w.b) { let v = 44 + (w.id as u32 % 5) * 14; [v; 3] } else { [140, 80, 36] };
        let mut over = |s: [u32; 4]| for n in 0..3 { c[n] = s[n] + c[n] * (255 - s[3]) / 255; };
        for (p, bury) in pets {
            let (q, o) = (&fr[p.ch], at(p, *bury));
            let (i, j) = (x as i32 - o.0, y as i32 - o.1);
            if i < 0 || j < 0 || i >= q.w as i32 || j >= q.h as i32 { continue; }
            let i = if p.flip { q.w - 1 - i as usize } else { i as usize };
            let o = (j as usize * q.w + i) * 4;
            let s = &q.f[p.frame][o..o + 4];
            over([s[0] as u32, s[1] as u32, s[2] as u32, s[3] as u32]);
        }
        let s = f.px[(y / 3) * f.w + x / 3];
        over([s & 255, s >> 8 & 255, s >> 16 & 255, s >> 24]);
        let o = (y * 1600 + x) * 3;
        (out[o], out[o + 1], out[o + 2]) = (c[2] as u8, c[1] as u8, c[0] as u8);
    } }
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), 1600, 900);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}

/// Вікна сходинками: сніг верхніх вікон не повинен лягати на обличчя. SCENE_PREVIEW=тека
#[test]
fn stairs() {
    let win = |id, l, t, r, b| Win { id, l, t, r, b, platform: true };
    let world = World { mode: Mode::Panel, vl: 0.0, vr: 1600.0, l: 0.0, t: 0.0, r: 1600.0, b: 852.0,
        wins: vec![win(3, 150.0, 640.0, 900.0, 820.0), win(2, 420.0, 540.0, 1200.0, 760.0), win(1, 700.0, 440.0, 1500.0, 700.0)] };
    let mut f = Field::new(0.0, 0.0, 1600.0, 900.0, 852.0, 3.0, 5);
    f.set_level(3);
    for _ in 0..3000 { f.sync(&world.wins, |_| false); f.step(1.0 / 20.0); }
    let fr: Vec<_> = (0..4).map(|c| sprite::frames(c, 170.0)).collect();
    let mut rng = Rng(9);
    let mut pets: Vec<(Pet, f32)> = [(0, 480.0, 600.0), (1, 780.0, 500.0), (2, 1300.0, 400.0), (3, 1100.0, 840.0)].map(|(c, x, y)| { let mut p = Pet::new(c, x, y, 170.0); p.drop_down(); (p, 0.0) }).into_iter().collect();
    for (p, bury) in &mut pets {
        while !p.grounded() { p.step(1.0 / 60.0, &world, &mut rng, 1.0); }
        *bury = f.depth(p.on, p.x, 20.0) * 0.5;
    }
    assert_eq!(pets.iter().map(|p| p.0.on).collect::<Vec<_>>(), [Some(3), Some(2), Some(1), None]);
    if let Some(d) = std::env::var_os("SCENE_PREVIEW") {
        f.front = vec![3];
        compose(&std::path::Path::new(&d).join("active.png"), &mut f, &[], &pets, &fr, &world.wins, true);
        f.front.clear();
        for m in [false, true] { compose(&std::path::Path::new(&d).join(format!("stairs_{}.png", m as u8)), &mut f, &[], &pets, &fr, &world.wins, m); }
    }
}

/// Уся сцена без Windows: SCENE_PREVIEW=тека cargo test scene
#[test]
fn scene() {
    let mut world = World { mode: Mode::Panel, vl: 0.0, vr: 1600.0, l: 0.0, t: 0.0, r: 1600.0, b: 852.0, wins: vec![Win { id: 9, l: 450.0, t: 480.0, r: 1250.0, b: 800.0, platform: true }] };
    let (mut rng, mut game, mut puffs) = (Rng(4242), Game::default(), vec![]);
    let mut f = Field::new(0.0, 0.0, 1600.0, 900.0, 852.0, 3.0, 5);
    f.set_level(3);
    let fr: Vec<_> = (0..4).map(|c| sprite::frames(c, 170.0)).collect();
    let mut pets: Vec<(Pet, f32)> = (0..4).map(|c| (Pet::new(c, 200.0 + 380.0 * c as f32, 852.0, 170.0), 0.0)).collect();
    for _ in 0..1800 { f.sync(&world.wins, |_| false); f.step(1.0 / 20.0); }
    game.start(&mut rng);
    for k in 0..600 {
        let dt = 1.0 / 60.0;
        if k == 560 { world.wins.clear(); }
        for (p, bury) in &mut pets {
            p.step(dt, &world, &mut rng, 1.4);
            let goal = if p.grounded() { f.depth(p.on, p.x, 20.0) * 0.5 } else { 0.0 };
            *bury += (goal - *bury) * dt * 12.0;
        }
        game.step(dt, &mut pets.iter_mut().map(|p| &mut p.0).collect::<Vec<_>>(), &world, &mut rng, &mut puffs, [false; 4]);
        for (x, y, n, q) in puffs.drain(..) { f.burst(x, y, n, q); }
        f.sync(&world.wins, |_| true); f.step(dt);
        let Some(dir) = std::env::var_os("SCENE_PREVIEW") else { continue };
        if ![300, 420, 575].contains(&k) { continue; }
        let fx = game.fx(&pets.iter().map(|p| (&p.0, p.1)).collect::<Vec<_>>());
        compose(&std::path::Path::new(&dir).join(format!("scene_{k}.png")), &mut f, &fx, &pets, &fr, &world.wins, true);
    }
    assert!(game.score.iter().sum::<u32>() > 0);
}

/// Вікно закрили над чібі: на голові росте шапка, чібі стоїть, трясеться, шапка зникає, сніг лежить унизу. SCENE_PREVIEW=тека
#[test]
fn snow_cap() {
    for (size, active) in [(170.0, false), (100.0, false), (170.0, true)] {
        let mut world = World { mode: Mode::Panel, vl: 0.0, vr: 1600.0, l: 0.0, t: 0.0, r: 1600.0, b: 852.0,
            wins: vec![Win { id: 9, l: 100.0, t: 330.0, r: 1500.0, b: 600.0, platform: true }] };
        let (mut rng, mut f) = (Rng(77), Field::new(0.0, 0.0, 1600.0, 900.0, 852.0, 3.0, 5));
        f.set_level(3);
        let fr: Vec<_> = (0..4).map(|c| sprite::frames(c, size)).collect();
        let mut pets: Vec<(Pet, f32)> = (0..4).map(|c| (Pet::new(c, 300.0 + 330.0 * c as f32, 852.0, size), 0.0)).collect();
        for _ in 0..2400 { f.sync(&world.wins, |_| false); f.step(1.0 / 20.0); }
        assert!((0..4).all(|c| !f.carries(c)), "звичайний снігопад шапок не робить");
        f.set_level(0);
        world.wins.clear();
        // Під вікном, що закрили, відкрилося інше, на весь екран, і стало активним.
        if active { world.wins.push(Win { id: 4, l: 0.0, t: 0.0, r: 1600.0, b: 852.0, platform: false }); f.front = vec![4]; }
        let (mut had, mut shook) = ([false; 4], [false; 4]);
        for k in 0..480 {
            let dt = 1.0 / 60.0;
            for (p, _) in &mut pets { p.step(dt, &world, &mut rng, 1.0); }
            f.sync(&world.wins, |_| true);
            let masks: Vec<Mask> = pets.iter().map(|(p, b)| { let q = &fr[p.ch];
                Mask { ch: p.ch, lean: sprite::lean(p.frame, p.size, p.flip), on: Some(0), x: (p.x - q.ax).round() as i32, y: (p.y - p.lift - b - q.foot).round() as i32, w: q.w, h: q.h, flip: p.flip, px: &q.f[p.frame] } }).collect();
            f.heads(&masks);
            f.step(dt);
            for (p, _) in &mut pets { snow::snowed(p, &mut f, dt); had[p.ch] |= f.carries(p.ch); shook[p.ch] |= matches!(p.act, Act::Shake { .. }); }
            if let (Some(d), true) = (std::env::var_os("SCENE_PREVIEW"), [18, 40, 75, 125, 150, 170, 200].contains(&k)) {
                compose(&std::path::Path::new(&d).join(format!("cap_{size}_{}_{k:03}.png", active as u8)), &mut f, &[], &pets, &fr, &world.wins, true);
            }
        }
        assert_eq!((had, shook), ([true; 4], [true; 4]), "розмір {size}, активне {active}");
        assert!((0..4).all(|c| !f.carries(c)), "усі струсили сніг");
    }
}

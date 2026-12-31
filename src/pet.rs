//! Поведінка чібі. Тут немає викликів Windows, тому все покрито тестами.
use crate::config::Mode;
use crate::sprite::JUMP;

pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a).max(0.0) * self.f() }
}

/// Вікно на екрані; список іде від верхнього до нижнього.
#[derive(Clone, Copy, Debug)]
pub struct Win { pub id: isize, pub l: f32, pub t: f32, pub r: f32, pub b: f32, pub platform: bool }

/// vl, vr: лівий і правий край усіх моніторів разом.
pub struct World { pub mode: Mode, pub vl: f32, pub vr: f32, pub l: f32, pub t: f32, pub r: f32, pub b: f32, pub wins: Vec<Win> }

impl World {
    pub fn win(&self, id: isize) -> Option<&Win> { self.wins.iter().find(|w| w.id == id && w.platform) }
    /// Чи видно верхній край вікна в точці x (не закритий вікнами вище).
    pub fn stand(&self, id: isize, x: f32) -> bool {
        for w in &self.wins {
            if w.id == id { return w.platform && x >= w.l && x <= w.r && x >= self.l && x <= self.r; }
            if x >= w.l && x < w.r && self.top_of(id).map_or(false, |t| t + 2.0 >= w.t && t + 2.0 < w.b) { return false; }
        }
        false
    }
    fn top_of(&self, id: isize) -> Option<f32> { self.win(id).map(|w| w.t) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Idle { left: f32 },
    Walk { tx: f32, ty: f32, run: f32 },
    Hop { t: f32, dur: f32, h: f32, left: u8, pose: bool },
    Leap { t: f32, dur: f32, x0: f32, y0: f32, to: Option<isize>, tx: f32, h: f32 },
    Fall { v: f32 },
    /// Ліпить сніжку, кидає її, отримала сніжкою.
    Make { t: f32 },
    Throw { t: f32 },
    Hit { t: f32, dir: f32 },
    /// Струшує сніг із голови.
    Shake { t: f32 },
    /// Чібі тримають мишкою; координати задає курсор.
    Drag,
    /// Виїжджає за край екрана (dir: -1 ліворуч, 1 праворуч).
    Exit { dir: f32, v: f32 },
}

pub struct Pet {
    pub ch: usize, pub x: f32, pub y: f32, pub lift: f32, pub flip: bool, pub frame: usize,
    pub act: Act, pub on: Option<isize>, on_l: f32, phase: f32, pub size: f32,
}

/// Тривалість одного стрибка, виміряна з відео (Моніка: своя).
const JUMP_T: [f32; 4] = [0.37, 0.75, 0.38, 0.45];

impl Pet {
    pub fn new(ch: usize, x: f32, y: f32, size: f32) -> Self {
        Pet { ch, x, y, lift: 0.0, flip: false, frame: 2, act: Act::Idle { left: 0.5 + ch as f32 * 0.7 },
              on: None, on_l: 0.0, phase: 0.0, size }
    }
    /// Клік: два стрибки зі зміною пози, як у відео.
    pub fn jump(&mut self) {
        if matches!(self.act, Act::Idle { .. } | Act::Walk { .. }) || matches!(self.act, Act::Hop { pose: false, .. }) {
            self.act = Act::Hop { t: 0.0, dur: JUMP_T[self.ch], h: self.size * 0.5, left: 2, pose: true };
        }
    }
    /// Ухиляється від сніжки стрибком.
    pub fn dodge(&mut self) {
        if matches!(self.act, Act::Idle { .. } | Act::Walk { .. }) { self.act = Act::Hop { t: 0.0, dur: 0.55, h: self.size * 0.75, left: 1, pose: true }; }
    }
    /// У чібі влучили: відкидає в бік польоту. У стрибку чи в руці стан не змінюється.
    pub fn hit(&mut self, dir: f32) {
        if !matches!(self.act, Act::Drag | Act::Exit { .. } | Act::Leap { .. } | Act::Fall { .. }) { self.act = Act::Hit { t: 0.0, dir }; }
    }
    /// Стоїть на опорі (а не летить і не в руці).
    pub fn grounded(&self) -> bool { !matches!(self.act, Act::Drag | Act::Exit { .. } | Act::Leap { .. } | Act::Fall { .. }) }
    pub fn grab(&mut self) { self.y -= self.lift; self.lift = 0.0; self.on = None; self.frame = JUMP; self.act = Act::Drag; }
    /// Відпустили мишку. edge: курсор уперся в лівий (-1) чи правий (1) край.
    pub fn release(&mut self, edge: f32, w: &World) {
        let dir = if edge != 0.0 { edge } else if self.x <= w.vl { -1.0 } else if self.x >= w.vr { 1.0 } else { 0.0 };
        if dir != 0.0 { self.act = Act::Exit { dir, v: self.size * 2.0 }; return; }
        if w.mode == Mode::Desktop { self.act = Act::Idle { left: 0.8 }; return; }
        // Кинули на вікно: застрибує на його верхній край; інакше падає вниз.
        let under = w.wins.iter().find(|p| self.x >= p.l && self.x < p.r && self.y - 4.0 >= p.t && self.y - 4.0 < p.b);
        let (to, tx, gy) = match under {
            Some(p) if p.platform && p.t >= w.t + self.size * 0.6 && p.t < w.b && w.stand(p.id, self.x) => (Some(p.id), self.x - p.l, p.t),
            _ if self.y > w.b => (None, self.x.clamp(w.l + self.margin(), w.r - self.margin()), w.b),
            _ => { self.act = Act::Fall { v: 0.0 }; return }
        };
        let d = (gy - self.y).abs();
        self.act = Act::Leap { t: 0.0, dur: 0.25 + (d / self.size).sqrt() * 0.16, x0: self.x, y0: self.y, to, tx, h: self.size * 0.12 };
    }
    /// Чи повністю зникла за краєм (half: половина ширини картинки).
    pub fn gone(&self, half: f32, w: &World) -> bool {
        matches!(self.act, Act::Exit { dir, .. } if if dir < 0.0 { self.x + half < w.vl } else { self.x - half > w.vr })
    }
    pub fn drop_down(&mut self) { self.y -= self.lift; self.lift = 0.0; self.on = None; self.act = Act::Fall { v: 0.0 }; }
    fn rest(&mut self, r: &mut Rng) { self.lift = 0.0; self.frame = 2; self.act = Act::Idle { left: r.range(0.6, 4.0) }; }
    fn margin(&self) -> f32 { self.size * 0.3 }

    pub fn step(&mut self, dt: f32, w: &World, r: &mut Rng, speed: f32) {
        match &mut self.act {
            Act::Drag => return,
            Act::Exit { dir, v } => {
                *v = (*v + self.size * 14.0 * dt).min(self.size * 9.0);
                self.x += *dir * *v * dt;
                return;
            }
            _ => {}
        }
        let m = self.margin();
        // Якщо відпустили частково за межами, плавно повертається, без ривка.
        let slide = self.size * 4.0 * dt;
        if w.mode == Mode::Desktop {
            if self.on.is_some() || matches!(self.act, Act::Leap { .. } | Act::Fall { .. }) { self.y -= self.lift; self.on = None; self.rest(r); }
            self.y += (self.y.clamp((w.t + self.size).min(w.b), w.b) - self.y).clamp(-slide, slide);
        } else if !matches!(self.act, Act::Leap { .. } | Act::Fall { .. }) {
            match self.on {
                Some(id) => match w.win(id).copied() {
                    Some(p) => {
                        self.x += p.l - self.on_l; self.on_l = p.l; self.y = p.t;
                        if let Act::Walk { tx, .. } = &mut self.act { *tx = tx.clamp(p.l + m, (p.r - m).max(p.l + m)); }
                        if !w.stand(id, self.x) || p.t < w.t + self.size * 0.6 || p.t > w.b { self.drop_down(); }
                    }
                    None => self.drop_down(),
                },
                None if self.y < w.b - 1.0 => self.drop_down(),
                None => self.y = w.b,
            }
        }
        if self.on.is_none() { self.x += (self.x.clamp(w.l + m, w.r - m) - self.x).clamp(-slide, slide); }

        match self.act {
            Act::Idle { left } => {
                self.frame = 2; self.lift = 0.0;
                if left > dt { self.act = Act::Idle { left: left - dt } } else { self.choose(w, r) }
            }
            Act::Walk { tx, ty, run } => {
                let (dx, dy) = (tx - self.x, if w.mode == Mode::Desktop { ty - self.y } else { 0.0 });
                let dist = dx.hypot(dy);
                let v = self.size * 0.42 * speed * run * dt;
                if dist <= v.max(0.5) { self.x = tx; if w.mode == Mode::Desktop { self.y = ty } self.rest(r); return; }
                self.x += dx / dist * v; self.y += dy / dist * v;
                if dx.abs() > 2.0 { self.flip = dx > 0.0; }
                self.phase += dt * (7.0 + 4.0 * (run * speed - 1.0).clamp(-0.5, 2.0));
                let s = self.phase.sin();
                self.frame = (2.0 + s * 2.0).round() as usize;
                self.lift = s.abs() * self.size * 0.035 * run.sqrt();
            }
            Act::Hop { t, dur, h, left, pose } => {
                let t = t + dt;
                self.frame = if pose { JUMP } else { 2 };
                if t < dur {
                    let p = t / dur;
                    self.lift = 4.0 * h * p * (1.0 - p);
                    self.act = Act::Hop { t, dur, h, left, pose };
                } else if left > 1 {
                    self.lift = 0.0;
                    self.act = Act::Hop { t: (t - dur).min(dur * 0.5), dur, h, left: left - 1, pose };
                } else { self.rest(r); }
            }
            Act::Leap { t, dur, x0, y0, to, tx, h } => {
                let t = t + dt;
                self.frame = JUMP; self.lift = 0.0;
                let goal = match to {
                    None => Some((tx, w.b)),
                    Some(id) => w.win(id).map(|p| ((p.l + tx).min(p.r - m), p.t)),
                };
                let Some((gx, gy)) = goal else { self.act = Act::Fall { v: 0.0 }; return };
                let p = (t / dur).min(1.0);
                self.x = x0 + (gx - x0) * p;
                self.y = y0 + (gy - y0) * p - 4.0 * h * p * (1.0 - p);
                if p < 1.0 { self.act = Act::Leap { t, dur, x0, y0, to, tx, h }; }
                else if let Some(id) = to {
                    if w.stand(id, self.x) { self.land(id, w, r) } else { self.act = Act::Fall { v: 0.0 } }
                } else { self.y = w.b; self.on = None; self.rest(r); }
            }
            Act::Make { t } => {
                self.lift = 0.0;
                self.frame = (2.0 + (t * 22.0).sin() * 1.4).round() as usize;
                if t > 2.0 { self.rest(r); } else { self.act = Act::Make { t: t + dt }; }
            }
            Act::Throw { t } => {
                let p = (t / 0.4).min(1.0);
                self.frame = JUMP;
                self.lift = self.size * 0.5 * p * (1.0 - p);
                if p < 1.0 { self.act = Act::Throw { t: t + dt }; } else { self.rest(r); }
            }
            Act::Hit { t, dir } => {
                let p = (t / 0.55).min(1.0);
                self.x += dir * self.size * 1.6 * (1.0 - p) * dt;
                self.lift = self.size * 0.5 * p * (1.0 - p);
                self.frame = if (dir > 0.0) != self.flip { 4 } else { 0 };
                if p < 1.0 { self.act = Act::Hit { t: t + dt, dir }; } else { self.rest(r); }
            }
            Act::Shake { t } => {
                self.lift = 0.0;
                self.frame = (2.0 + (t * 34.0).sin() * 2.4).round().clamp(0.0, 4.0) as usize;
                if t > 1.0 { self.rest(r); } else { self.act = Act::Shake { t: t + dt }; }
            }
            Act::Drag | Act::Exit { .. } => {}
            Act::Fall { v } => {
                self.frame = JUMP; self.lift = 0.0;
                let v = (v + self.size * 14.0 * dt).min(self.size * 14.0);
                let y1 = self.y + v * dt;
                let hit = w.wins.iter().filter(|p| p.platform && p.t >= self.y && p.t <= y1 && p.t < w.b
                        && p.t >= w.t + self.size * 0.6 && w.stand(p.id, self.x))
                    .min_by(|a, b| a.t.total_cmp(&b.t)).map(|p| p.id);
                if let Some(id) = hit { self.land(id, w, r) }
                else if y1 >= w.b { self.y = w.b; self.on = None; self.rest(r) }
                else { self.y = y1; self.act = Act::Fall { v } }
            }
        }
    }

    fn land(&mut self, id: isize, w: &World, r: &mut Rng) {
        if let Some(p) = w.win(id) { self.on = Some(id); self.on_l = p.l; self.y = p.t; }
        self.rest(r);
    }

    fn choose(&mut self, w: &World, r: &mut Rng) {
        let m = self.margin();
        let q = r.f();
        if q < 0.12 {
            // Маленький підскок у звичайній позі
            self.act = Act::Hop { t: 0.0, dur: 0.2, h: self.size * 0.1, left: 1 + (r.f() < 0.4) as u8, pose: false };
            return;
        }
        if q < 0.22 { self.jump(); return; }
        if w.mode == Mode::Panel && q < 0.45 && self.leap(w, r) { return; }
        let run = if r.f() < 0.3 { 2.1 } else { 1.0 };
        let (l, rr) = match self.on.and_then(|i| w.win(i)) { Some(p) => (p.l.max(w.l), p.r.min(w.r)), None => (w.l, w.r) };
        let reach = self.size * 4.0;
        let tx = r.range((l + m).max(self.x - reach), (rr - m).min(self.x + reach));
        let ty = if w.mode == Mode::Desktop { r.range((w.t + self.size).max(self.y - reach * 0.5), w.b.min(self.y + reach * 0.5)) } else { self.y };
        self.act = Act::Walk { tx, ty, run };
    }

    fn leap(&mut self, w: &World, r: &mut Rng) -> bool {
        let m = self.margin();
        let mut opts: Vec<(Option<isize>, f32, f32)> = Vec::new();
        if self.on.is_some() { opts.push((None, r.range((w.l + m).max(self.x - 400.0), (w.r - m).min(self.x + 400.0)), w.b)); }
        for p in w.wins.iter().filter(|p| p.platform && Some(p.id) != self.on && p.t >= w.t + self.size * 0.6 && p.t < w.b - 20.0) {
            let (a, b) = (p.l.max(w.l) + m, p.r.min(w.r) - m);
            if b <= a { continue; }
            let x = r.range(a, b);
            if w.stand(p.id, x) { opts.push((Some(p.id), x, p.t)); }
        }
        if opts.is_empty() { return false; }
        let (to, x, y) = opts[((r.f() * opts.len() as f32) as usize).min(opts.len() - 1)];
        let d = (x - self.x).hypot(y - self.y);
        self.flip = x > self.x;
        let tx = match to.and_then(|i| w.win(i)) { Some(p) => x - p.l, None => x };
        self.act = Act::Leap { t: 0.0, dur: 0.45 + (d / self.size).sqrt() * 0.16, x0: self.x, y0: self.y, to, tx, h: self.size * 0.45 };
        self.on = None; self.lift = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;
    fn world(mode: Mode, wins: Vec<Win>) -> World { World { mode, vl: 0.0, vr: 2560.0, l: 0.0, t: 0.0, r: 2560.0, b: 1392.0, wins } }
    fn win(id: isize, l: f32, t: f32, r: f32, b: f32) -> Win { Win { id, l, t, r, b, platform: true } }

    #[test]
    fn click_matches_video() {
        for ch in 0..4 {
            let w = world(Mode::Desktop, vec![]);
            let (mut p, mut r) = (Pet::new(ch, 500.0, 800.0, 200.0), Rng(7));
            p.jump();
            let (mut t, mut top, mut landings, mut prev) = (0.0, 0f32, 0, 0.0);
            while matches!(p.act, Act::Hop { .. }) {
                p.step(DT, &w, &mut r, 1.0); t += DT; top = top.max(p.lift);
                if matches!(p.act, Act::Hop { .. }) { assert_eq!(p.frame, JUMP); }
                if p.lift < 1.0 && prev >= 1.0 || p.lift > prev && prev < top * 0.3 && t > JUMP_T[ch] && landings == 0 { landings += 1; }
                prev = p.lift;
            }
            assert!((t - 2.0 * JUMP_T[ch]).abs() < 0.05, "{t}");
            assert!((top - 100.0).abs() < 3.0);
            assert_eq!((p.frame, p.lift), (2, 0.0));
        }
    }
    #[test]
    fn desktop_stays_inside_and_moves() {
        let w = world(Mode::Desktop, vec![]);
        let (mut p, mut r) = (Pet::new(0, 500.0, 800.0, 170.0), Rng(99));
        let (mut lo, mut hi, mut jumps) = (f32::MAX, 0f32, 0);
        for _ in 0..60 * 600 {
            p.step(DT, &w, &mut r, 1.0);
            assert!(p.x >= 0.0 && p.x <= 2560.0 && p.y >= 170.0 && p.y <= 1392.0);
            lo = lo.min(p.y); hi = hi.max(p.y); jumps += (p.frame == JUMP) as u32;
        }
        assert!(hi - lo > 300.0 && jumps > 100);
    }
    #[test]
    fn visits_windows_rides_and_falls() {
        let mut w = world(Mode::Panel, vec![win(1, 600.0, 700.0, 1600.0, 1200.0)]);
        let (mut p, mut r) = (Pet::new(0, 900.0, 1392.0, 170.0), Rng(5));
        let mut n = 0;
        while p.on != Some(1) { p.step(DT, &w, &mut r, 1.0); n += 1; assert!(n < 60 * 600); }
        assert_eq!(p.y, 700.0);
        p.act = Act::Idle { left: 9.0 };
        let x = p.x;
        w.wins[0].l += 50.0; w.wins[0].r += 50.0; w.wins[0].t += 30.0;
        p.step(DT, &w, &mut r, 1.0);
        assert!((p.x - x - 50.0).abs() < 0.01 && p.y == 730.0);
        w.wins.clear();
        p.step(DT, &w, &mut r, 1.0);
        assert!(matches!(p.act, Act::Fall { .. }));
        for _ in 0..120 { p.step(DT, &w, &mut r, 1.0); }
        assert!(p.on.is_none() && p.y == 1392.0);
    }
    #[test]
    fn dragged_out_leaves_smoothly_and_only_then_is_gone() {
        for (edge, x) in [(-1.0, 60.0), (1.0, 2500.0), (0.0, -5.0), (0.0, 2561.0)] {
            for mode in [Mode::Desktop, Mode::Panel] {
                let (w, mut r) = (world(mode, vec![]), Rng(3));
                let mut p = Pet::new(0, 900.0, 800.0, 170.0);
                p.grab(); (p.x, p.y) = (x, 600.0); p.step(DT, &w, &mut r, 1.0);
                assert_eq!((p.x, p.y), (x, 600.0));
                p.release(edge, &w);
                let mut n = 0;
                while !p.gone(100.0, &w) {
                    let q = p.x; p.step(DT, &w, &mut r, 1.0); n += 1;
                    assert!((p.x - q).abs() < 30.0 && p.y == 600.0 && p.frame == JUMP && n < 90);
                }
                assert!(p.x + 100.0 < 0.0 || p.x - 100.0 > 2560.0);
            }
        }
    }
    #[test]
    fn dropping_on_window_floor_and_desktop() {
        let w = world(Mode::Panel, vec![win(1, 600.0, 700.0, 1600.0, 1200.0)]);
        for (x, y, on, end) in [(900.0, 1000.0, Some(1), 700.0), (900.0, 500.0, Some(1), 700.0), (300.0, 600.0, None, 1392.0), (300.0, 1430.0, None, 1392.0)] {
            let (mut p, mut r) = (Pet::new(1, 900.0, 1392.0, 170.0), Rng(11));
            p.grab(); (p.x, p.y) = (x, y); p.release(0.0, &w);
            let mut n = 0;
            while matches!(p.act, Act::Leap { .. } | Act::Fall { .. }) { let q = p.y; p.step(DT, &w, &mut r, 1.0); n += 1; assert!(n < 120 && (p.y - q).abs() < 45.0); }
            assert_eq!((p.on, p.y, p.x), (on, end, x));
        }
        let w = world(Mode::Desktop, vec![]);
        let (mut p, mut r) = (Pet::new(1, 900.0, 1000.0, 170.0), Rng(11));
        p.grab(); (p.x, p.y) = (20.0, 90.0); p.release(0.0, &w);
        for _ in 0..30 { let q = (p.x, p.y); p.step(DT, &w, &mut r, 1.0); assert!((p.x - q.0).abs() < 13.0 && (p.y - q.1).abs() < 13.0); }
        assert!((p.x - 51.0).abs() < 0.01 && (p.y - 170.0).abs() < 0.01);
    }
    #[test]
    fn covered_edge_is_not_standable() {
        let w = world(Mode::Panel, vec![win(2, 0.0, 100.0, 1000.0, 1300.0), win(1, 500.0, 700.0, 1600.0, 1200.0)]);
        assert!(!w.stand(1, 800.0));
        assert!(w.stand(1, 1200.0));
        assert!(!w.stand(1, 1700.0));
    }
    #[test]
    fn mode_switch_falls_to_taskbar() {
        let (mut p, mut r) = (Pet::new(2, 500.0, 400.0, 170.0), Rng(3));
        let w = world(Mode::Panel, vec![]);
        for _ in 0..90 { p.step(DT, &w, &mut r, 1.0); }
        assert_eq!(p.y, 1392.0);
    }
}
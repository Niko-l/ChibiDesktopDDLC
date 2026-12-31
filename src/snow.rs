//! Сніг одного монітора: сніжинки, кучугури, грудки. Без викликів Windows, тому все покрито тестами.
//! Усі внутрішні координати в «клітинках»: одна клітинка = p екранних пікселів.
use crate::pet::{Act, Pet, Rng, Win};

/// Скільки сніжинок припадає на 1000 клітинок площі для кожного рівня.
const DENSITY: [f32; 4] = [0.0, 0.3, 0.75, 1.7];
const WIN_MAX: f32 = 9.0;
const FLOOR_MAX: f32 = 13.0;
/// За скільки секунд тануть кучугури.
const MELT: f32 = 1.6;
const GRAVITY: f32 = 260.0;
const FLOOR: isize = 0;

struct Flake { x: f32, y: f32, v: f32, phase: f32, kind: u8 }
/// Грудка снігу, що падає; vol: скільки снігу додасть там, де впаде.
/// near: розсип від чібі, він перед усіма вікнами. shed: сніг вікна, яке щойно зникло; над головою чібі його видно завжди.
struct Clump { x: f32, y: f32, vx: f32, vy: f32, vol: f32, near: bool, shed: bool }
struct Pile { id: isize, l: f32, t: f32, r: f32, x0: i32, top: i32, h: Vec<f32>, hidden: bool, z: usize }

/// Те, що малюється поверх чібі (координати екранні).
pub enum Fx { Ball { x: f32, y: f32, r: f32 }, Splat { x: f32, y: f32, k: f32 } }

/// Силует чібі на екрані: сніг інших вікон малюється під нею. on: опора, на якій вона стоїть (0: підлога, None: у повітрі).
/// ch: хто це, lean: на скільки пікселів голова зсунута нахилом.
pub struct Mask<'a> { pub ch: usize, pub lean: f32, pub on: Option<isize>, pub x: i32, pub y: i32, pub w: usize, pub h: usize, pub flip: bool, pub px: &'a [u8] }
impl Mask<'_> {
    fn solid(&self, x: f32, y: f32) -> bool {
        let (i, j) = (x as i32 - self.x, y as i32 - self.y);
        if i < 0 || j < 0 || i >= self.w as i32 || j >= self.h as i32 { return false; }
        let i = if self.flip { self.w - 1 - i as usize } else { i as usize };
        self.px[(j as usize * self.w + i) * 4 + 3] > 90
    }
}

/// Снігова шапка на голові чібі. h: товщина в кожному стовпчику, top: верх волосся під ним (клітинки екрана), x0: перший стовпчик.
#[derive(Default)]
struct Cap { x0: i32, h: Vec<f32>, top: Vec<Option<i32>>, max: Vec<f32>, since: f32, calm: f32, loose: f32, lean: f32 }
impl Cap {
    fn volume(&self) -> f32 { self.h.iter().sum() }
    fn drop_all(&mut self) { self.h.fill(0.0); (self.since, self.calm, self.loose) = (0.0, 0.0, 0.0); }
    fn top_at(&self, x: i32) -> Option<i32> { self.top.get(usize::try_from(x - self.x0).ok()?).copied().flatten() }
    /// Приймає грудку, повертає, скільки не вмістилося.
    fn add(&mut self, x: i32, vol: f32) -> f32 {
        let mut rest = vol;
        for o in [0, -1, 1] {
            let Ok(k) = usize::try_from(x - self.x0 + o) else { continue };
            if k >= self.h.len() || self.top[k].is_none() { continue; }
            let v = (self.max[k] - self.h[k]).clamp(0.0, rest);
            self.h[k] += v; rest -= v;
        }
        if rest < vol { if self.since <= 0.0 { self.since = 0.001; } self.calm = 0.0; }
        rest
    }
    /// Сніг скочується з вищих місць у нижчі, тож шапка кругла, а не повторює пасма.
    fn relax(&mut self) {
        for _ in 0..2 { for i in 1..self.h.len() {
            let (Some(a), Some(b)) = (self.top[i - 1], self.top[i]) else { continue };
            let d = (b as f32 - self.h[i]) - (a as f32 - self.h[i - 1]);
            let (from, to) = if d > 0.0 { (i - 1, i) } else { (i, i - 1) };
            let v = ((d.abs() - 1.1).max(0.0) * 0.3).min(self.h[from]);
            self.h[from] -= v; self.h[to] += v;
        } }
    }
}

pub struct Field {
    caps: [Cap; 4],
    ox: f32, oy: f32, pub p: f32, pub w: usize, pub h: usize, floor_px: f32,
    level: usize, flakes: Vec<Flake>, clumps: Vec<Clump>, piles: Vec<Pile>, wins: Vec<Win>, rng: Rng, time: f32, melt: f32,
    /// Активне вікно (і його власник): сніг падає за ним, але лягає на верхній край.
    pub front: Vec<isize>,
    pub px: Vec<u32>,
}

/// Плавна нерівність верху кучугури, 0.55..1.
fn bumps(i: usize, id: isize) -> f32 {
    let (x, s) = (i as f32, (id as usize % 97) as f32);
    0.78 + 0.12 * (x * 0.061 + s).sin() + 0.07 * (x * 0.143 + s * 2.0).sin() + 0.03 * (x * 0.37 + s).sin()
}

impl Pile {
    fn new(id: isize, x0: i32, top: i32, n: usize) -> Pile {
        Pile { id, l: 0.0, t: 0.0, r: 0.0, x0, top, h: vec![0.0; n], hidden: false, z: usize::MAX }
    }
    fn max(&self) -> f32 { if self.id == FLOOR { FLOOR_MAX } else { WIN_MAX } }
    fn add(&mut self, i: i32, vol: f32, spread: i32, limit: f32) {
        let share = vol / (2 * spread + 1) as f32;
        for k in i - spread..=i + spread {
            if k < 0 || k >= self.h.len() as i32 { continue; }
            let cap = self.max() * bumps(k as usize, self.id) * limit;
            let h = &mut self.h[k as usize];
            if *h < cap { *h = (*h + share).min(cap); }
        }
    }
    /// Крутий схил осипається; біля країв вікна сніг сходить нанівець.
    fn relax(&mut self) {
        let n = self.h.len();
        for i in 1..n {
            let d = self.h[i] - self.h[i - 1];
            let over = (d.abs() - 1.1).max(0.0) * 0.25 * d.signum();
            self.h[i] -= over; self.h[i - 1] += over;
        }
        if self.id != FLOOR {
            for k in 0..n.min(12) {
                let cap = 1.0 + k as f32 * 1.4;
                for i in [k, n - 1 - k] { if self.h[i] > cap { self.h[i] += (cap - self.h[i]) * 0.2; } }
            }
        }
    }
    /// Вікно зрушило на dx клітинок: сніг за інерцією відстає, збивається в горби й сиплеться з країв.
    fn slide(&mut self, dx: f32, lost: &mut Vec<(i32, f32)>) {
        let n = self.h.len() as i32;
        let a = (-dx * 0.14).clamp(-3.0, 3.0);
        let (old, base, f) = (self.h.clone(), a.floor(), a - a.floor());
        self.h.fill(0.0);
        for (i, &v) in old.iter().enumerate() {
            let m = v * (0.4 + 0.4 * (i as f32 * 0.09 + self.id as usize as f32 % 7.0).sin());
            self.h[i] += v - m;
            for (o, q) in [(base as i32, 1.0 - f), (base as i32 + 1, f)] {
                let k = i as i32 + o;
                if k < 0 || k >= n { if m * q > 0.02 { lost.push((k.clamp(0, n - 1), m * q)); } } else { self.h[k as usize] += m * q; }
            }
        }
    }
}

fn covered(wins: &[Win], z: usize, x: f32, y: f32) -> bool {
    wins.iter().take(z).any(|w| x >= w.l && x < w.r && y >= w.t && y < w.b)
}

impl Field {
    pub fn new(l: f32, t: f32, r: f32, b: f32, floor: f32, p: f32, seed: u64) -> Field {
        let (w, h) = (((r - l) / p).ceil() as usize, ((b - t) / p).ceil() as usize);
        let mut f = Field { caps: Default::default(), ox: l, oy: t, p, w, h, floor_px: floor, level: 0, flakes: vec![], clumps: vec![], piles: vec![], wins: vec![],
            rng: Rng(seed | 1), time: 0.0, melt: 0.0, front: vec![], px: vec![0; w * h] };
        f.piles.push(Pile::new(FLOOR, 0, ((floor - t) / p).round() as i32, w));
        f
    }
    pub fn set_floor(&mut self, floor: f32) {
        self.floor_px = floor;
        let top = ((floor - self.oy) / self.p).round() as i32;
        self.piles[0].top = top;
    }
    fn want(&self) -> usize { (DENSITY[self.level] * (self.w * self.h) as f32 / 1000.0) as usize }
    pub fn set_level(&mut self, level: usize) { self.level = level.min(3); }
    pub fn quiet(&self) -> bool { self.flakes.is_empty() && self.clumps.is_empty() && self.melt <= 0.0 && !(0..4).any(|c| self.carries(c)) }
    /// Розтоплює всі кучугури (також на прихованих вікнах); сніг, що падає, лишається.
    pub fn clear(&mut self) { self.melt = MELT; }

    fn flake(&mut self, y: f32) -> Flake {
        let q = self.rng.f();
        let kind = if q < 0.5 { 0 } else if q < 0.8 { 1 } else if q < 0.94 { 2 } else { 3 };
        Flake { x: self.rng.range(0.0, self.w as f32), y, v: self.rng.range(16.0, 24.0) + kind as f32 * 5.0,
            phase: self.rng.range(0.0, 6.28), kind }
    }
    fn clump(&mut self, x: f32, y: f32, vx: f32, vol: f32) {
        if vol < 0.02 || self.clumps.len() > 4000 { return; }
        let (a, b) = (self.rng.range(-9.0, 9.0), self.rng.range(-22.0, 12.0));
        self.clumps.push(Clump { x, y, vx: vx + a, vy: b, vol, near: false, shed: false });
    }
    /// Розсип від сніжки чи приземлення (екранні координати).
    pub fn burst(&mut self, x: f32, y: f32, n: usize, power: f32) {
        let (x, y) = ((x - self.ox) / self.p, (y - self.oy) / self.p);
        for _ in 0..n {
            let (a, b) = (self.rng.range(-1.0, 1.0) * power, -self.rng.range(0.2, 1.0) * power);
            self.clumps.push(Clump { x, y, vx: a, vy: b, vol: 0.25, near: true, shed: false });
        }
    }

    /// Де зараз голови чібі: верх силуету в кожному стовпчику. Кого в списку немає, той шапку втрачає.
    pub fn heads(&mut self, masks: &[Mask]) {
        let p = self.p;
        for ch in 0..4 {
            let Some(m) = masks.iter().find(|m| m.ch == ch) else { self.caps[ch].drop_all(); self.caps[ch].top.fill(None); continue };
            let (half, size) = ((m.w as f32 / 2.0 / p) as i32, m.h as f32 * 285.0 / 340.0 / p);
            let n = 2 * half as usize + 1;
            let x0 = ((m.x as f32 + m.w as f32 / 2.0 + m.lean - self.ox) / p).floor() as i32 - half;
            let c = &mut self.caps[ch];
            if c.h.len() != n { *c = Cap { h: vec![0.0; n], top: vec![None; n], max: vec![0.0; n], ..Cap::default() }; }
            (c.x0, c.lean) = (x0, m.lean);
            for k in 0..n {
                let sx = self.ox + ((x0 + k as i32) as f32 + 0.5) * p;
                c.top[k] = (0..m.h as i32 / 2).find(|j| m.solid(sx, (m.y + j) as f32)).map(|j| (((m.y + j) as f32 - self.oy) / p).floor() as i32);
            }
            let Some(high) = c.top.iter().flatten().min().copied() else { continue };
            for t in &mut c.top { if t.map_or(false, |t| (t - high) as f32 > size * 0.17) { *t = None; } }
            let (a, b) = (c.top.iter().position(|t| t.is_some()).unwrap(), c.top.iter().rposition(|t| t.is_some()).unwrap());
            for k in 0..n {
                let u = (k as f32 - (a + b) as f32 / 2.0) / ((b - a) as f32 / 2.0 + 1.0);
                c.max[k] = if c.top[k].is_some() { size * 0.15 * (1.0 - u * u).max(0.0).sqrt() } else { 0.0 };
            }
            // Голова повернулася: сніг, що опинився повз неї, зсувається до середини.
            let mid = n / 2;
            for k in 0..mid { if c.top[k].is_none() { c.h[k + 1] += std::mem::take(&mut c.h[k]); } }
            for k in (mid + 1..n).rev() { if c.top[k].is_none() { c.h[k - 1] += std::mem::take(&mut c.h[k]); } }
            for k in 0..n { let over = c.h[k] - c.max[k] * 1.3; if over > 0.0 { c.h[k] -= over; c.loose += over; } }
        }
    }
    pub fn carries(&self, ch: usize) -> bool { self.caps[ch].since > 0.0 }
    /// Струшує частку k шапки: грудки розлітаються вбоки й лягають там, де впадуть.
    fn shake(&mut self, ch: usize, k: f32) {
        let c = &mut self.caps[ch];
        for h in &mut c.h { let v = *h * k.clamp(0.0, 1.0); *h -= v; c.loose += v; }
        if k >= 1.0 && c.loose < 0.8 { c.drop_all(); }
    }

    fn shed(&mut self, p: Pile) {
        let from = self.clumps.len();
        self.spill(p);
        for c in &mut self.clumps[from..] { c.shed = true; }
    }
    fn spill(&mut self, p: Pile) {
        for (i, v) in p.h.iter().enumerate() { self.clump((p.x0 + i as i32) as f32, p.top as f32 - v * 0.5, 0.0, *v); }
    }

    /// Звіряє кучугури з вікнами. gone(id): вікно закрили, згорнули чи розгорнули на весь екран.
    pub fn sync(&mut self, wins: &[Win], gone: impl Fn(isize) -> bool) {
        self.wins.clear();
        self.wins.extend_from_slice(wins);
        let (ox, oy, p) = (self.ox, self.oy, self.p);
        for pile in &mut self.piles[1..] { pile.hidden = true; }
        for (z, w) in wins.iter().enumerate().filter(|(_, w)| w.platform) {
            let (x0, top) = (((w.l - ox) / p).round() as i32, ((w.t - oy) / p).round() as i32);
            let n = ((w.r - w.l) / p).round().max(1.0) as usize;
            let Some(k) = self.piles.iter().position(|q| q.id == w.id) else {
                let mut q = Pile::new(w.id, x0, top, n);
                (q.l, q.t, q.r, q.z) = (w.l, w.t, w.r, z);
                self.piles.push(q);
                continue;
            };
            let mut lost = Vec::new();
            let q = &mut self.piles[k];
            (q.hidden, q.z) = (false, z);
            let (dl, dr, dt) = (w.l - q.l, w.r - q.r, w.t - q.t);
            if dl != 0.0 || dr != 0.0 || dt != 0.0 {
                if (dl - dr).abs() > 0.5 || n != q.h.len() {
                    // Змінили розмір: сніг лишається на місці, зайве падає.
                    let mut h = vec![0.0; n];
                    let shift = if (dl - dr).abs() > 0.5 { q.x0 - x0 } else { 0 };
                    for (i, &v) in q.h.iter().enumerate() {
                        let j = i as i32 + shift;
                        if j >= 0 && (j as usize) < n { h[j as usize] = v } else { lost.push((j, v)); }
                    }
                    q.h = h;
                } else {
                    if dl != 0.0 { q.slide(dl / p, &mut lost); }
                    // Від трусіння верх потроху обсипається.
                    let shake = (dl.abs() + dt.abs()) / p * 0.0025;
                    for i in 0..n {
                        if q.h[i] > 1.0 && self.rng.f() < shake { let v = q.h[i] * 0.25; q.h[i] -= v; lost.push((i as i32, v)); }
                    }
                }
                (q.l, q.t, q.r, q.x0, q.top) = (w.l, w.t, w.r, x0, top);
            }
            let y = top as f32 - 1.0;
            for (i, v) in lost { self.clump((x0 + i) as f32, y, 0.0, v); }
        }
        let mut k = 1;
        while k < self.piles.len() {
            if self.piles[k].hidden && gone(self.piles[k].id) { let q = self.piles.swap_remove(k); self.shed(q); } else { k += 1; }
        }
    }

    /// Де (індекс кучугури, стовпчик) зупиниться частинка, що рухається вниз від y0 до y1.
    /// phase: сніжинка (частина їх пролітає перед вікном, для кожного вікна своя); None: грудка, лягає завжди.
    fn hit(&self, x: f32, y0: f32, y1: f32, phase: Option<f32>) -> Option<(usize, i32)> {
        let mut best: Option<(usize, i32, f32)> = None;
        for (k, p) in self.piles.iter().enumerate() {
            if p.hidden || k > 0 && phase.map_or(false, |f| (f * 97.0 + (p.id as usize % 1009) as f32 * 0.618).fract() > 0.6) { continue; }
            let i = x.floor() as i32 - p.x0;
            if i < 0 || i >= p.h.len() as i32 { continue; }
            let s = p.top as f32 - p.h[i as usize];
            // Дно ловить усе, що до нього долетіло.
            if y1 < s || k > 0 && y0 > s + 1.5 { continue; }
            if k > 0 && self.hides(p, x, p.top as f32 - 1.0) { continue; }
            if best.map_or(true, |b| s < b.2) { best = Some((k, i, s)); }
        }
        best.map(|b| (b.0, b.1))
    }
    fn hides(&self, p: &Pile, x: f32, y: f32) -> bool { covered(&self.wins, p.z, self.ox + (x + 0.5) * self.p, self.oy + (y + 0.5) * self.p) }

    /// Чи ховає цю клітинку активне вікно: воно тут найвище.
    fn behind(&self, x: i32, y: i32) -> bool {
        if self.front.is_empty() { return false; }
        let (x, y) = (self.ox + (x as f32 + 0.5) * self.p, self.oy + (y as f32 + 0.5) * self.p);
        self.wins.iter().find(|w| x >= w.l && x < w.r && y >= w.t && y < w.b).map_or(false, |w| self.front.contains(&w.id))
    }

    /// Чи над головою якогось чібі цей стовпчик.
    fn above_head(&self, x: i32, y: i32) -> bool { self.caps.iter().any(|c| c.top_at(x).map_or(false, |t| y <= t)) }
    /// Ловить грудку головою. Повертає true, якщо вона вся лишилася на шапці.
    fn catch(&mut self, k: usize, y0: f32) -> bool {
        let c = &self.clumps[k];
        let (x, y1, shed) = (c.x.floor() as i32, c.y, c.shed);
        if c.near || c.vy <= 0.0 { return false; }
        for ch in 0..4 {
            let Some(t) = self.caps[ch].top_at(x) else { continue };
            let s = t as f32 - self.caps[ch].h[(x - self.caps[ch].x0) as usize];
            if y1 < s || y0 > t as f32 + 2.0 || !shed && self.behind(x, s as i32 - 1) { continue; }
            let rest = self.caps[ch].add(x, self.clumps[k].vol);
            if rest < 0.02 { return true; }
            self.clumps[k].vol = rest;
        }
        false
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        for ch in 0..4 {
            let c = &mut self.caps[ch];
            if c.since > 0.0 { c.since += dt; c.calm += dt; c.relax(); }
            while self.caps[ch].loose >= 0.8 {
                let c = &mut self.caps[ch];
                c.loose -= 0.8;
                let (k, dir) = ((self.rng.f() * c.top.len() as f32) as usize, c.lean.signum());
                // Стовпчик поза головою: беремо середину.
                let k = if c.top[k.min(c.top.len() - 1)].is_some() { k.min(c.top.len() - 1) } else { c.top.len() / 2 };
                let Some(y) = c.top[k] else { continue };
                let (x, y) = ((c.x0 + k as i32) as f32, y as f32 - c.h[k]);
                let (vx, vy) = (dir * self.rng.range(10.0, 75.0) + self.rng.range(-25.0, 25.0), -self.rng.range(15.0, 75.0));
                self.clumps.push(Clump { x, y, vx, vy, vol: 0.8, near: true, shed: false });
            }
        }
        let want = self.want();
        // Перше ввімкнення заповнює весь екран одразу, далі сніжинки летять згори.
        if self.flakes.is_empty() { for _ in 0..want { let y = self.rng.range(0.0, self.h as f32 * 0.9); let f = self.flake(y); self.flakes.push(f); } }
        while self.flakes.len() < want { let y = self.rng.range(-60.0, -2.0); let f = self.flake(y); self.flakes.push(f); }
        let wind = (self.time * 0.13).sin() * 4.0;
        let mut k = 0;
        while k < self.flakes.len() {
            let f = &mut self.flakes[k];
            let y0 = f.y;
            f.y += f.v * dt;
            f.x = (f.x + (wind + (self.time * 1.3 + f.phase).sin() * 6.0) * dt).rem_euclid(self.w as f32);
            let (x, y1, phase, kind) = (f.x, f.y, f.phase, f.kind);
            let Some((p, i)) = self.hit(x, y0, y1, Some(phase)) else { k += 1; continue };
            // Під вікном, що закриває панель, сніг не наростає.
            if p > 0 || !self.hides(&self.piles[0], x, self.piles[0].top as f32 - 1.0) { self.piles[p].add(i, 2.0 + kind as f32 * 0.8, 3, 1.0); }
            if self.flakes.len() > want { self.flakes.swap_remove(k); }
            else { let y = self.rng.range(-12.0, -2.0); self.flakes[k] = self.flake(y); k += 1; }
        }
        let mut k = 0;
        while k < self.clumps.len() {
            let c = &mut self.clumps[k];
            let y0 = c.y;
            c.vy = (c.vy + GRAVITY * dt).min(300.0);
            c.vx *= 1.0 - (1.5 * dt).min(1.0);
            c.x += c.vx * dt; c.y += c.vy * dt;
            let (x, y1, down, vol) = (c.x, c.y, c.vy > 0.0, c.vol);
            if x < -8.0 || x > self.w as f32 + 8.0 { self.clumps.swap_remove(k); continue; }
            if self.catch(k, y0) { self.clumps.swap_remove(k); continue; }
            let vol = vol.min(self.clumps[k].vol);
            match if down { self.hit(x, y0, y1, None) } else { None } {
                Some((p, i)) => { self.piles[p].add(i, vol, 1, 1.9); self.clumps.swap_remove(k); }
                None if y1 > self.h as f32 + 4.0 => { self.clumps.swap_remove(k); }
                None => k += 1,
            }
        }
        for p in &mut self.piles { if !p.hidden { p.relax(); } }
        if self.melt > 0.0 {
            // Лінійно до нуля, скільки б снігу не було.
            let k = ((self.melt - dt) / self.melt).max(0.0);
            self.melt -= dt;
            for h in self.piles.iter_mut().flat_map(|p| p.h.iter_mut()).chain(self.caps.iter_mut().flat_map(|c| c.h.iter_mut())) { *h *= k; }
        }
    }

    fn pile(&self, on: Option<isize>) -> Option<&Pile> { let id = on.unwrap_or(FLOOR); self.piles.iter().find(|p| p.id == id) }
    /// Середня глибина снігу під чібі, у пікселях екрана.
    pub fn depth(&self, on: Option<isize>, x: f32, half: f32) -> f32 {
        let Some(p) = self.pile(on) else { return 0.0 };
        let (a, b) = (((x - half - self.ox) / self.p) as i32 - p.x0, ((x + half - self.ox) / self.p) as i32 - p.x0);
        let (a, b) = (a.clamp(0, p.h.len() as i32 - 1) as usize, b.clamp(0, p.h.len() as i32 - 1) as usize);
        // Сніг на панелі, схований за активним вікном, ніг не закриває.
        let seen = |i: usize| p.id != FLOOR || !self.behind(p.x0 + i as i32, p.top - 1);
        (a..=b.max(a)).filter(|&i| seen(i)).map(|i| p.h[i]).sum::<f32>() / (b.max(a) - a + 1) as f32 * self.p
    }
    /// Чібі притоптує сніг (k: частка, що лишається); повертає, скільки прибрано.
    pub fn press(&mut self, on: Option<isize>, x: f32, half: f32, k: f32) {
        let id = on.unwrap_or(FLOOR);
        let (ox, s) = (self.ox, self.p);
        let Some(p) = self.piles.iter_mut().find(|p| p.id == id) else { return };
        let low = p.max() * 0.3;
        let (a, b) = (((x - half - ox) / s) as i32 - p.x0, ((x + half - ox) / s) as i32 - p.x0);
        for i in a.max(0)..=b.min(p.h.len() as i32 - 1) { let h = &mut p.h[i as usize]; if *h > low { *h = (*h * k).max(low); } }
    }

    fn dot(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h { self.px[y as usize * self.w + x as usize] = c; }
    }
    /// far: частинка далеко, активне вікно її закриває.
    fn stamp(&mut self, x: i32, y: i32, far: bool, art: &[&str]) {
        let (hw, hh) = (art[0].len() as i32 / 2, art.len() as i32 / 2);
        for (j, row) in art.iter().enumerate() {
            for (i, ch) in row.bytes().enumerate() {
                let c = match ch { b'#' => WHITE, b'+' => PALE, b'o' => EDGE, _ => continue };
                let (x, y) = (x - hw + i as i32, y - hh + j as i32);
                if !far || !self.behind(x, y) { self.dot(x, y, c); }
            }
        }
    }
    /// Малює кадр у self.px (BGRA з домноженою альфою).
    pub fn render(&mut self, fx: &[Fx], masks: &[Mask]) {
        self.px.fill(0);
        for k in 0..self.flakes.len() {
            let f = &self.flakes[k];
            let (x, y) = (f.x as i32, f.y.floor() as i32);
            match f.kind {
                0 => self.stamp(x, y, true, &["+"]),
                1 => self.stamp(x, y, true, &["##", "#+"]),
                2 => self.stamp(x, y, true, &["o#o", "###", "o#o"]),
                _ => self.stamp(x, y, true, &["#.#.#", ".o#o.", "#####", ".o#o.", "#.#.#"]),
            }
        }
        for k in 0..self.piles.len() {
            if self.piles[k].hidden { continue; }
            let p = &self.piles[k];
            let floor = p.id == FLOOR;
            let near = if floor { false } else { let (l, r, t) = (p.l, p.r, p.t);
                self.wins.iter().take(p.z).any(|w| w.l < r && w.r > l && w.t < t && w.b > t - WIN_MAX * 2.0 * self.p) };
            // Чібі, які стоять не на цій кучугурі, але чиї силуети її перетинають.
            let (id, y1) = (p.id, self.oy + p.top as f32 * self.p);
            let over: Vec<&Mask> = masks.iter().filter(|m| m.on != Some(id) && (m.y as f32) < y1 && (m.y + m.h as i32) as f32 > y1 - FLOOR_MAX * 2.2 * self.p).collect();
            for i in 0..self.piles[k].h.len() {
                let p = &self.piles[k];
                let (x, n, top) = (p.x0 + i as i32, p.h[i].round() as i32, p.top);
                if n < 1 || x < 0 || x >= self.w as i32 { continue; }
                // Контур помітний і на схилах: сусід нижчий.
                let side = |j: i32| if j < 0 || j >= p.h.len() as i32 { if floor { n } else { 0 } } else { p.h[j as usize].round() as i32 };
                let low = side(i as i32 - 1).min(side(i as i32 + 1));
                for q in 0..n {
                    let y = top - n + q;
                    if near && self.hides(&self.piles[k], x as f32, y as f32) || floor && self.behind(x, y) { continue; }
                    let (sx, sy) = (self.ox + (x as f32 + 0.5) * self.p, self.oy + (y as f32 + 0.5) * self.p);
                    if over.iter().any(|m| m.solid(sx, sy)) { continue; }
                    let up = n - q; // висота клітинки над опорою
                    let c = if q == 0 || up > low { EDGE } else if q <= 2 { WHITE }
                        else if up == 1 && n > 3 { SHADE } else if up <= n / 2 && (x + y) & 1 == 0 { MILK2 } else { MILK };
                    self.dot(x, y, c);
                }
            }
        }
        for ch in 0..4 {
            if !self.carries(ch) { continue; }
            let c = &self.caps[ch];
            // Верх шапки в стовпчику; без снігу: дуже низько, тоді сусід має видимий бік.
            let line = |i: i32| usize::try_from(i).ok().filter(|&i| i < c.h.len() && c.h[i].round() >= 1.0).and_then(|i| c.top[i].map(|t| t - c.h[i].round() as i32)).unwrap_or(i32::MAX);
            let mut dots = Vec::new();
            for i in 0..c.h.len() as i32 {
                let (s, x) = (line(i), c.x0 + i);
                if s == i32::MAX { continue; }
                // Низ шапки заходить на волосся: сніг лежить на голові, а не за нею.
                let (t, low) = (c.top[i as usize].unwrap() + 1 + (c.h[i as usize] / 3.0).min(2.0) as i32, line(i - 1).max(line(i + 1)));
                for y in s..=t {
                    let (sx, sy) = (self.ox + (x as f32 + 0.5) * self.p, self.oy + (y as f32 + 0.5) * self.p);
                    // Інша чібі поруч: на її обличчя сніг не малюємо.
                    if masks.iter().any(|m| m.ch != ch && m.solid(sx, sy)) { continue; }
                    let c = if y == s || y < low { EDGE } else if y - s <= 2 { WHITE } else if y == t { SHADE } else if y - s > (t - s) / 2 && (x + y) & 1 == 0 { MILK2 } else { MILK };
                    dots.push((x, y, c));
                }
            }
            for (x, y, c) in dots { self.dot(x, y, c); }
        }
        for k in 0..self.clumps.len() {
            let c = &self.clumps[k];
            let (x, y, v, far) = (c.x as i32, c.y as i32, c.vol, !(c.near || c.shed && self.above_head(c.x as i32, c.y as i32)));
            if v < 0.6 { self.stamp(x, y, far, &["#"]); } else if v < 3.0 { self.stamp(x, y, far, &["##", "#+"]); } else { self.stamp(x, y, far, &["o#o", "###", "o+o"]); }
        }
        for f in fx {
            match *f {
                Fx::Ball { x, y, r } => {
                    let (cx, cy, r) = ((x - self.ox) / self.p, (y - self.oy) / self.p, r / self.p);
                    let n = r.ceil() as i32 + 1;
                    for j in -n..=n { for i in -n..=n {
                        let d = ((i * i + j * j) as f32).sqrt();
                        if d > r + 0.3 { continue; }
                        let c = if d > r - 0.7 { EDGE } else if (i + j) as f32 > r * 0.5 { MILK2 } else { WHITE };
                        self.dot(cx as i32 + i, cy as i32 + j, c);
                    } }
                }
                Fx::Splat { x, y, k } => {
                    let (cx, cy) = (((x - self.ox) / self.p) as i32, ((y - self.oy) / self.p) as i32);
                    // Пляма сповзає й тане.
                    for (i, j, r) in [(0, 0, 4.0), (-5, 2, 2.4), (5, -1, 2.6), (2, 5, 2.0), (-3, -4, 1.8)] {
                        let r = r * k.min(1.0);
                        let (cy, n) = (cy + ((1.0 - k.min(1.0)) * 5.0) as i32, r.ceil() as i32);
                        for b in -n..=n { for a in -n..=n {
                            let d = ((a * a + b * b) as f32).sqrt();
                            if d <= r { self.dot(cx + i + a, cy + j + b, if d > r - 0.8 { MILK2 } else { WHITE }); }
                        } }
                    }
                }
            }
        }
    }
    #[cfg(test)]
    fn volume(&self, id: isize) -> f32 { self.pile(Some(id)).map_or(0.0, |p| p.h.iter().sum()) }
}

const WHITE: u32 = 0xffffffff;
const MILK: u32 = 0xfff1f7ff;
const MILK2: u32 = 0xffd9e7fd;
const PALE: u32 = 0xffdceaff;
const SHADE: u32 = 0xffb7cdf3;
const EDGE: u32 = 0xff93b2e8;

/// Чібі зі снігом на голові: стоїть, поки сніг сиплеться, а тоді струшує його.
pub fn snowed(p: &mut Pet, f: &mut Field, dt: f32) {
    if !f.carries(p.ch) { return; }
    let c = &f.caps[p.ch];
    let big = c.volume() > c.h.len() as f32 * 0.4;
    let ready = c.since > 5.0 || big && c.calm > 0.7 && c.since > 1.3 + p.ch as f32 * 0.2;
    match p.act {
        Act::Idle { .. } | Act::Walk { .. } if ready => { p.lift = 0.0; p.act = Act::Shake { t: 0.0 }; }
        Act::Walk { .. } if big => { p.lift = 0.0; p.act = Act::Idle { left: 0.5 }; }
        Act::Idle { left } if big && left < 0.3 => p.act = Act::Idle { left: 0.3 },
        Act::Shake { t } if t > 0.15 => f.shake(p.ch, if t > 0.85 { 1.0 } else { dt / (0.9 - t) }),
        Act::Hit { .. } => f.shake(p.ch, dt * 7.0),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(id: isize, l: f32, t: f32, r: f32, b: f32) -> Win { Win { id, l, t, r, b, platform: true } }
    fn field() -> Field { let mut f = Field::new(0.0, 0.0, 1920.0, 1080.0, 1032.0, 3.0, 77); f.set_level(3); f }
    fn run(f: &mut Field, wins: &[Win], sec: f32) { for _ in 0..(sec * 30.0) as usize { f.sync(wins, |_| false); f.step(1.0 / 30.0); } }

    #[test]
    fn grows_on_windows_and_floor_with_limit() {
        let (mut f, w) = (field(), [win(5, 300.0, 400.0, 1200.0, 800.0)]);
        run(&mut f, &w, 60.0);
        let a = f.volume(5);
        assert!(a > 200.0 && f.volume(0) > 300.0, "{a} {}", f.volume(0));
        run(&mut f, &w, 900.0);
        assert!(f.piles.iter().all(|p| p.h.iter().all(|&h| h >= 0.0 && h <= p.max() * 1.05)));
        assert!(f.depth(Some(5), 700.0, 20.0) > 12.0);
    }
    #[test]
    fn closing_moves_snow_to_floor() {
        let (mut f, w) = (field(), [win(5, 300.0, 400.0, 1200.0, 800.0)]);
        run(&mut f, &w, 90.0);
        f.set_level(0); f.flakes.clear();
        let (a, b) = (f.volume(5), f.volume(0));
        f.sync(&[], |_| true);
        assert!(!f.clumps.is_empty() && f.pile(Some(5)).is_none());
        for _ in 0..200 { f.step(1.0 / 60.0); }
        assert!(f.quiet());
        let got = f.volume(0) - b;
        assert!(got > a * 0.7 && got < a * 1.05, "{a} -> {got}");
    }
    #[test]
    fn clearing_melts_everything_then_snow_returns() {
        let (mut f, w) = (field(), [win(5, 300.0, 400.0, 1200.0, 800.0), win(6, 100.0, 200.0, 280.0, 900.0)]);
        run(&mut f, &w, 60.0);
        let a = f.volume(5);
        f.clear();
        let hid = &w[..1]; // друге вікно на іншому віртуальному столі
        for _ in 0..24 { f.sync(hid, |_| false); f.step(1.0 / 30.0); }
        assert!(f.volume(5) > a * 0.2 && f.volume(5) < a * 0.8 && !f.quiet());
        while f.melt > 0.0 { f.sync(hid, |_| false); f.step(1.0 / 30.0); }
        assert!([0, 5, 6].iter().all(|&i| f.volume(i) == 0.0));
        run(&mut f, &w, 20.0);
        assert!(f.volume(5) > 20.0);
    }
    #[test]
    fn lower_front_window_gets_snow_too() {
        let mut f = field();
        let w = [win(2, 300.0, 700.0, 1200.0, 1000.0), win(1, 250.0, 300.0, 1250.0, 800.0)];
        run(&mut f, &w, 60.0);
        let (a, b) = (f.volume(1), f.volume(2));
        assert!(b > a * 0.2, "верхнє {a}, нижнє {b}");
    }
    #[test]
    fn foreign_snow_goes_under_chibi() {
        let (mut f, w) = (field(), [win(5, 300.0, 400.0, 1200.0, 800.0)]);
        run(&mut f, &w, 60.0);
        f.set_level(0); f.flakes.clear(); f.clumps.clear();
        let px = vec![255u8; 90 * 90 * 4];
        let mut at = |on| { f.render(&[], &[Mask { ch: 0, lean: 0.0, on, x: 600, y: 350, w: 90, h: 90, flip: false, px: &px }]); (f.px[(396 / 3) * f.w + 645 / 3] >> 24, f.px[(396 / 3) * f.w + 750 / 3] >> 24) };
        assert_eq!(at(Some(5)), (255, 255)); // своя кучугура закриває ноги
        assert_eq!(at(Some(0)), (0, 255));   // чужа ховається за чібі, але поруч видна
        assert_eq!(at(None), (0, 255));
    }
    #[test]
    fn snow_falls_behind_active_window_but_lands_on_it() {
        let mut f = field();
        // 7: активне; 3: невелике вікно перед ним; 5: сусіднє неактивне. Активне доходить до панелі.
        let w = [win(3, 500.0, 600.0, 760.0, 800.0), win(7, 300.0, 400.0, 1200.0, 1032.0), win(5, 1250.0, 400.0, 1800.0, 900.0)];
        run(&mut f, &[], 60.0); // на підлозі вже є кучугура
        f.front = vec![7];
        run(&mut f, &w, 60.0);
        assert!(f.volume(7) > 100.0, "{}", f.volume(7));
        assert_eq!(f.depth(Some(0), 1000.0, 20.0), 0.0);
        let mut seen = [0usize; 3];
        for _ in 0..40 {
            f.sync(&w, |_| false); f.step(1.0 / 30.0); f.render(&[], &[]);
            for y in 0..f.h { for x in 0..f.w {
                if f.px[y * f.w + x] == 0 { continue; }
                let (sx, sy) = (x as f32 * 3.0 + 1.5, y as f32 * 3.0 + 1.5);
                if let Some(k) = w.iter().position(|w| sx >= w.l && sx < w.r && sy >= w.t && sy < w.b) {
                    // Кучугура меншого вікна лежить на ньому, перед активним.
                    if k != 1 || sx < 497.0 || sx > 763.0 || sy < 540.0 || sy > 600.0 { seen[k] += 1; }
                }
            } }
        }
        assert!(seen[1] == 0 && seen[0] > 0 && seen[2] > 0, "{seen:?}");
        f.front.clear(); f.render(&[], &[]);
        assert!(f.depth(Some(0), 1000.0, 20.0) > 0.0);
    }
    #[test]
    fn hidden_desktop_keeps_snow() {
        let (mut f, w) = (field(), [win(5, 300.0, 400.0, 1200.0, 800.0)]);
        run(&mut f, &w, 40.0);
        let a = f.volume(5);
        f.sync(&[], |_| false); f.step(0.03);
        assert_eq!(f.volume(5), a);
    }
    #[test]
    fn dragging_bunches_and_sheds() {
        let mut f = field();
        let mut w = [win(5, 300.0, 400.0, 1200.0, 800.0)];
        run(&mut f, &w, 120.0);
        f.set_level(0); f.flakes.clear();
        let a = f.volume(5);
        let mut fell = 0;
        for k in 0..60 { let d = if k < 30 { 12.0 } else { -7.0 }; w[0].l += d; w[0].r += d; f.sync(&w, |_| false); f.step(1.0 / 60.0); fell = fell.max(f.clumps.len()); }
        let b = f.volume(5);
        assert!(fell > 3 && b < a && b > a * 0.3, "{a} -> {b}, {fell}");
    }
    #[test]
    fn covered_window_gets_no_snow_under_front_one() {
        let mut f = field();
        let w = [win(1, 200.0, 200.0, 900.0, 900.0), win(2, 300.0, 400.0, 1500.0, 800.0)];
        run(&mut f, &w, 60.0);
        let p = f.pile(Some(2)).unwrap();
        assert!(p.h[60..180].iter().all(|&h| h < 0.01) && p.h[250..350].iter().sum::<f32>() > 50.0);
    }
    /// Картинка для перегляду: SNOW_PREVIEW=шлях.png cargo test preview
    #[test]
    fn preview() {
        let Some(path) = std::env::var_os("SNOW_PREVIEW") else { return };
        let mut f = field();
        let mut w = [win(2, 200.0, 560.0, 1000.0, 900.0), win(1, 500.0, 300.0, 1500.0, 700.0)];
        run(&mut f, &w, 150.0);
        for _ in 0..14 { w[0].l += 14.0; w[0].r += 14.0; f.sync(&w, |_| false); f.step(1.0 / 60.0); }
        f.render(&[Fx::Ball { x: 1000.0, y: 200.0, r: 14.0 }, Fx::Splat { x: 1200.0, y: 200.0, k: 1.0 }], &[]);
        let mut out = Vec::new();
        for y in 0..f.h { for x in 0..f.w {
            let c = f.px[y * f.w + x];
            let (sx, sy) = (x as f32 * 3.0, y as f32 * 3.0);
            let bg = if sy >= 1032.0 { 0x181c26 } else if let Some(q) = w.iter().position(|w| sx >= w.l && sx < w.r && sy >= w.t && sy < w.b) { [0x2b2b2b, 0xf4f4f4][q] } else { 0x24508c };
            let c = if c >> 24 != 0 { c } else { bg };
            out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        } }
        let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), f.w as u32, f.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&out).unwrap();
    }
}

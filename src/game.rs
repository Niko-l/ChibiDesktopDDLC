//! Бій сніжками: раунд, польоти, влучання, рахунок. Без викликів Windows.
use crate::{pet::{Act, Pet, Rng, World}, snow::Fx};

pub const ROUND: f32 = 60.0;
const MAKE: f32 = 0.85;
const THROW_AT: f32 = 0.12;

struct Ball { x: f32, y: f32, vx: f32, vy: f32, r: f32, by: usize, seen: [bool; 4] }

#[derive(Default)]
pub struct Game {
    pub on: bool, pub left: f32, pub score: [u32; 4],
    cool: [f32; 4], aim: [Option<usize>; 4], splat: [f32; 4], balls: Vec<Ball>,
    /// Поза боєм: час до наступної сніжки й хто збирається відповісти.
    wait: f32, revenge: Option<(usize, f32)>,
}

/// Де розсипати сніг: x, y, кількість, сила.
pub type Puff = (f32, f32, usize, f32);

impl Game {
    pub fn start(&mut self, r: &mut Rng) {
        *self = Game { on: true, left: ROUND, ..Default::default() };
        for c in &mut self.cool { *c = r.range(0.4, 2.0); }
    }
    pub fn stop(&mut self) { self.on = false; self.wait = 15.0; self.revenge = None; self.balls.clear(); self.aim = [None; 4]; }
    pub fn busy(&self) -> bool { self.on || !self.balls.is_empty() || self.splat.iter().any(|&s| s > 0.0) }
    /// Переможці раунду (кілька, якщо нічия); порожньо, якщо ніхто не влучив.
    pub fn winners(&self) -> Vec<usize> {
        let m = *self.score.iter().max().unwrap();
        (0..4).filter(|&c| m > 0 && self.score[c] == m).collect()
    }

    /// Повертає true, коли раунд щойно скінчився. snowy: хто поза боєм має під ногами сніг і може кинути сніжку.
    pub fn step(&mut self, dt: f32, pets: &mut [&mut Pet], w: &World, r: &mut Rng, puffs: &mut Vec<Puff>, snowy: [bool; 4]) -> bool {
        for s in &mut self.splat { *s = (*s - dt).max(0.0); }
        if self.on {
            self.left -= dt;
        } else { self.casual(dt, pets, r, snowy); }
        for i in 0..pets.len() { self.think(i, dt, pets, r); }
        self.fly(dt, pets, w, r, puffs);
        if self.on && self.left <= 0.0 { self.left = 0.0; self.stop(); return true; }
        false
    }

    /// Поза боєм: зрідка хтось сам ліпить сніжку, а та, в яку влучили, інколи відповідає.
    fn casual(&mut self, dt: f32, pets: &mut [&mut Pet], r: &mut Rng, snowy: [bool; 4]) {
        let ready: Vec<usize> = (0..pets.len()).filter(|&i| snowy[pets[i].ch] && matches!(pets[i].act, Act::Idle { .. } | Act::Walk { .. })).collect();
        self.wait -= dt;
        let mut who = None;
        if let Some((ch, t)) = &mut self.revenge {
            *t -= dt;
            if *t <= 0.0 {
                who = ready.iter().copied().find(|&i| pets[i].ch == *ch);
                if who.is_some() || *t < -3.0 { self.revenge = None; }
            }
        } else if self.wait <= 0.0 && !ready.is_empty() { who = Some(ready[((r.f() * ready.len() as f32) as usize).min(ready.len() - 1)]); }
        let Some(i) = who.filter(|_| pets.len() > 1) else { return };
        pets[i].lift = 0.0;
        pets[i].act = Act::Make { t: 0.0 };
        self.wait = r.range(12.0, 35.0);
    }

    fn think(&mut self, i: usize, dt: f32, pets: &mut [&mut Pet], r: &mut Rng) {
        let ch = pets[i].ch;
        self.cool[ch] -= dt;
        match pets[i].act {
            Act::Idle { .. } | Act::Walk { .. } if self.on && self.cool[ch] <= 0.0 && pets.len() > 1 => {
                pets[i].lift = 0.0;
                pets[i].act = Act::Make { t: 0.0 };
            }
            Act::Idle { left } if self.on && left > 0.5 => pets[i].act = Act::Idle { left: 0.5 },
            Act::Make { t } if t >= MAKE => {
                // Ближчих вибирають частіше.
                let mut best = (f32::MAX, None);
                for q in pets.iter().filter(|q| q.ch != ch && !matches!(q.act, Act::Drag | Act::Exit { .. })) {
                    let d = ((q.x - pets[i].x).hypot(q.y - pets[i].y) + 300.0) * r.range(0.4, 1.6);
                    if d < best.0 { best = (d, Some((q.ch, q.x))); }
                }
                self.cool[ch] = r.range(0.8, 2.4);
                let Some((to, x)) = best.1 else { pets[i].act = Act::Idle { left: 0.5 }; return };
                self.aim[ch] = Some(to);
                pets[i].flip = x > pets[i].x;
                pets[i].act = Act::Throw { t: 0.0 };
            }
            Act::Throw { t } if t >= THROW_AT => {
                let Some(to) = self.aim[ch].take() else { return };
                let Some(q) = pets.iter().find(|q| q.ch == to) else { return };
                let p = &pets[i];
                let (x, y) = (p.x + if p.flip { 0.25 } else { -0.25 } * p.size, p.y - p.lift - p.size * 0.6);
                let (tx, ty) = (q.x, q.y - q.size * 0.5);
                let d = (tx - x).hypot(ty - y);
                let time = 0.45 + d / 1500.0;
                let tx = tx + (r.f() + r.f() - 1.0) * (q.size * 0.25 + d * 0.12);
                let g = gravity(p.size);
                self.balls.push(Ball { x, y, vx: (tx - x) / time, vy: (ty - y) / time - g * time / 2.0, r: p.size * 0.075, by: ch, seen: [false; 4] });
            }
            Act::Make { .. } | Act::Throw { .. } => {}
            _ => self.aim[ch] = None,
        }
    }

    fn fly(&mut self, dt: f32, pets: &mut [&mut Pet], w: &World, r: &mut Rng, puffs: &mut Vec<Puff>) {
        let mut k = 0;
        'balls: while k < self.balls.len() {
            // Дрібні кроки, щоб швидка сніжка не проскочила крізь ціль.
            for _ in 0..4 {
                let b = &mut self.balls[k];
                let h = dt / 4.0;
                let g = pets.first().map_or(1500.0, |p| gravity(p.size));
                b.vy += g * h; b.x += b.vx * h; b.y += b.vy * h;
                for p in pets.iter_mut().filter(|p| p.ch != b.by && !matches!(p.act, Act::Exit { .. })) {
                    let (dx, y) = (b.x - p.x, p.y - p.lift);
                    // Помітили сніжку: іноді встигають підстрибнути.
                    if !b.seen[p.ch] && dx * b.vx < 0.0 && dx.abs() < b.vx.abs() * 0.28 + p.size * 0.3 && (b.y - y + p.size * 0.5).abs() < p.size * 1.5 {
                        b.seen[p.ch] = true;
                        if r.f() < 0.3 { p.dodge(); }
                    }
                    if dx.abs() < p.size * 0.27 && b.y > y - p.size * 0.92 && b.y < y - p.size * 0.04 {
                        puffs.push((b.x, b.y, 16, 75.0));
                        if self.on { self.score[b.by] += 1; } else if r.f() < 0.5 { self.revenge = Some((p.ch, 1.2)); }
                        self.splat[p.ch] = 1.6;
                        p.hit(if b.vx > 0.0 { 1.0 } else { -1.0 });
                        self.balls.swap_remove(k);
                        continue 'balls;
                    }
                }
                if b.y >= w.b { puffs.push((b.x, w.b - 6.0, 9, 45.0)); self.balls.swap_remove(k); continue 'balls; }
                if b.x < w.vl - 200.0 || b.x > w.vr + 200.0 { self.balls.swap_remove(k); continue 'balls; }
            }
            k += 1;
        }
    }

    /// Сніжки в руках і в повітрі та сніг на обличчях. bury: на скільки чібі піднято через сніг.
    pub fn fx(&self, pets: &[(&Pet, f32)]) -> Vec<Fx> {
        let mut v = Vec::new();
        for &(p, bury) in pets {
            let y = p.y - p.lift - bury;
            if self.splat[p.ch] > 0.0 { v.push(Fx::Splat { x: p.x, y: y - p.size * 0.52, k: self.splat[p.ch] * 1.5 }); }
            let side = if p.flip { 0.25 } else { -0.25 } * p.size;
            match p.act {
                Act::Make { t } => v.push(Fx::Ball { x: p.x + side * 0.8, y: y - p.size * 0.2, r: p.size * 0.075 * (0.3 + 0.7 * (t / MAKE).min(1.0)) }),
                Act::Throw { .. } if self.aim[p.ch].is_some() => v.push(Fx::Ball { x: p.x + side, y: y - p.size * 0.6, r: p.size * 0.075 }),
                _ => {}
            }
        }
        v.extend(self.balls.iter().map(|b| Fx::Ball { x: b.x, y: b.y, r: b.r }));
        v
    }
}

fn gravity(size: f32) -> f32 { size * 9.0 }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::Win;
    fn world(wins: Vec<Win>) -> World { World { mode: crate::config::Mode::Panel, vl: 0.0, vr: 2560.0, l: 0.0, t: 0.0, r: 2560.0, b: 1392.0, wins } }

    #[test]
    fn full_round_scores_and_ends() {
        for seed in [3, 99, 12345] {
            let w = world(vec![Win { id: 1, l: 600.0, t: 700.0, r: 1600.0, b: 1200.0, platform: true }]);
            let mut r = Rng(seed);
            let mut pets: Vec<Pet> = (0..4).map(|c| Pet::new(c, 400.0 + 500.0 * c as f32, 1392.0, 170.0)).collect();
            let (mut g, mut puffs, mut n) = (Game::default(), vec![], 0);
            g.start(&mut r);
            loop {
                for p in &mut pets { p.step(1.0 / 60.0, &w, &mut r, 1.0); assert!(p.x > -1.0 && p.x < 2561.0 && p.y <= 1392.0); }
                n += 1;
                if g.step(1.0 / 60.0, &mut pets.iter_mut().collect::<Vec<_>>(), &w, &mut r, &mut puffs, [false; 4]) { break; }
                assert!(n < 3700);
            }
            let sum: u32 = g.score.iter().sum();
            println!("рахунок {:?}, кидків {}", g.score, puffs.len());
            assert!(sum >= 10 && puffs.len() as u32 > sum, "{:?}", g.score);
            assert!(!g.on && !g.winners().is_empty());
        }
    }
    #[test]
    fn casual_throws_only_with_snow() {
        for snow in [false, true] {
            let (w, mut r, mut g, mut v) = (world(vec![]), Rng(8), Game::default(), vec![]);
            let mut pets: Vec<Pet> = (0..4).map(|c| Pet::new(c, 400.0 + 500.0 * c as f32, 1392.0, 170.0)).collect();
            let (mut thrown, mut had) = (0, 0);
            for _ in 0..60 * 300 {
                for p in &mut pets { p.step(1.0 / 60.0, &w, &mut r, 1.0); }
                assert!(!g.step(1.0 / 60.0, &mut pets.iter_mut().collect::<Vec<_>>(), &w, &mut r, &mut v, [snow; 4]));
                if g.balls.len() > had { thrown += 1; }
                had = g.balls.len();
            }
            println!("за 5 хв сніжок: {thrown}");
            assert!(if snow { (8..=40).contains(&thrown) } else { thrown == 0 });
            assert_eq!(g.score, [0; 4]);
        }
    }
    #[test]
    fn dragged_chibi_does_not_throw() {
        let (w, mut r, mut g) = (world(vec![]), Rng(5), Game::default());
        g.start(&mut r);
        let mut a = Pet::new(0, 300.0, 1392.0, 170.0); a.grab();
        let mut b = Pet::new(1, 900.0, 1392.0, 170.0); b.grab();
        let mut v = vec![];
        for _ in 0..600 { g.step(1.0 / 60.0, &mut [&mut a, &mut b], &w, &mut r, &mut v, [true; 4]); }
        assert!(g.balls.is_empty() && v.is_empty());
    }
}

//! Розпакування PNG і підготовка кадрів потрібного розміру.
pub const W: usize = 340;
pub const H: usize = 340;
pub const AX: f32 = 170.0;
pub const FOOT: f32 = 330.0;
/// Нахили для ходьби (градуси) + останній кадр: поза стрибка.
pub const TILT: [f32; 5] = [-4.0, -2.0, 0.0, 2.0, 4.0];
pub const JUMP: usize = 5;

static PNG: [[&[u8]; 2]; 4] = [
    [include_bytes!("../assets/sayori_idle.png"), include_bytes!("../assets/sayori_jump.png")],
    [include_bytes!("../assets/natsuki_idle.png"), include_bytes!("../assets/natsuki_jump.png")],
    [include_bytes!("../assets/yuri_idle.png"), include_bytes!("../assets/yuri_jump.png")],
    [include_bytes!("../assets/monika_idle.png"), include_bytes!("../assets/monika_jump.png")],
];
pub static TRAY: &[u8] = include_bytes!("../assets/tray.png");

/// Повертає (ширина, висота, BGRA з домноженою альфою).
pub fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut r = png::Decoder::new(bytes).read_info().expect("png");
    let mut b = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut b).expect("png");
    assert!(i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight);
    for p in b.chunks_exact_mut(4) {
        let a = p[3] as u32;
        let m = |v: u8| ((v as u32 * a + 127) / 255) as u8;
        (p[0], p[1], p[2]) = (m(p[2]), m(p[1]), m(p[0]));
    }
    (i.width as usize, i.height as usize, b)
}

fn render(src: &[u8], k: f32, deg: f32, w: usize, h: usize) -> Vec<u8> {
    const SS: usize = 2;
    let (s, c) = deg.to_radians().sin_cos();
    let (ax, ay) = (AX * k, FOOT * k);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for q in 0..SS * SS {
                let dx = x as f32 + ((q % SS) as f32 + 0.5) / SS as f32 - ax;
                let dy = y as f32 + ((q / SS) as f32 + 0.5) / SS as f32 - ay;
                let sx = (dx * c + dy * s) / k + AX - 0.5;
                let sy = (-dx * s + dy * c) / k + FOOT - 0.5;
                let (fx, fy) = (sx.floor(), sy.floor());
                let (tx, ty) = (sx - fx, sy - fy);
                for (ox, oy, wt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)),
                                     (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                    let (ix, iy) = (fx as i32 + ox, fy as i32 + oy);
                    if ix < 0 || iy < 0 || ix >= W as i32 || iy >= H as i32 { continue; }
                    let o = (iy as usize * W + ix as usize) * 4;
                    for n in 0..4 { acc[n] += src[o + n] as f32 * wt; }
                }
            }
            let o = (y * w + x) * 4;
            for n in 0..4 { out[o + n] = (acc[n] / (SS * SS) as f32 + 0.5) as u8; }
            // Майже прозора тінь не повинна перехоплювати кліки.
            if out[o + 3] < 6 { out[o..o + 4].fill(0); }
        }
    }
    out
}

/// На скільки пікселів нахил кадру зсуває голову (вправо: додатне).
pub fn lean(frame: usize, size: f32, flip: bool) -> f32 {
    let d = TILT.get(frame).map_or(0.0, |t| t.to_radians().sin() * size * 0.85);
    if flip { -d } else { d }
}

pub struct Frames { pub w: usize, pub h: usize, pub ax: f32, pub foot: f32, pub f: Vec<Vec<u8>> }

pub fn frames(ch: usize, size: f32) -> Frames {
    // Найвищий персонаж займає близько 285 px полотна.
    let k = size / 285.0;
    let (w, h) = ((W as f32 * k).ceil() as usize, (H as f32 * k).ceil() as usize);
    let idle = decode(PNG[ch][0]).2;
    let mut f: Vec<_> = TILT.iter().map(|&t| render(&idle, k, t, w, h)).collect();
    f.push(render(&decode(PNG[ch][1]).2, k, 0.0, w, h));
    Frames { w, h, ax: AX * k, foot: FOOT * k, f }
}

#[test]
fn all_sprites_render() {
    for c in 0..4 {
        let fr = frames(c, 170.0);
        assert_eq!(fr.f.len(), 6);
        for f in &fr.f {
            assert!(f.chunks(4).filter(|p| p[3] > 200).count() > 5000);
            assert!(f.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        }
        assert_ne!(fr.f[2], fr.f[JUMP]);
    }
}

/// Кадр спокою в повному розмірі (BGRA з домноженою альфою).
pub fn idle(ch: usize) -> Vec<u8> { decode(PNG[ch][0]).2 }

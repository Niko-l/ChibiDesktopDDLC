//! Табло раунду: чотири обличчя з рахунком, час, а наприкінці переможниця.
use crate::sprite;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

pub struct Hud { pub hwnd: isize, k: f32, heads: Vec<Vec<u8>>, head: usize, shown: String }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Згладжена маска тексту: ширина, висота, непрозорість.
fn text(s: &str, px: i32) -> (usize, usize, Vec<u8>) {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let font = CreateFontW(-px, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, wide("Segoe UI").as_ptr());
        let of = SelectObject(dc, font as _);
        let t: Vec<u16> = s.encode_utf16().collect();
        let mut z: SIZE = zeroed();
        GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut z);
        let (w, h) = (z.cx.max(1) as usize, z.cy.max(1) as usize);
        let (bmp, bits) = dib(dc, w, h);
        let ob = SelectObject(dc, bmp as _);
        SetTextColor(dc, 0xffffff); SetBkColor(dc, 0); SetBkMode(dc, OPAQUE as _);
        TextOutW(dc, 0, 0, t.as_ptr(), t.len() as i32);
        GdiFlush();
        let m = if bits.is_null() { vec![0; w * h] } else { std::slice::from_raw_parts(bits, w * h).iter().map(|c| (c >> 8) as u8).collect() };
        SelectObject(dc, ob); SelectObject(dc, of); DeleteObject(bmp as _); DeleteObject(font as _); DeleteDC(dc);
        (w, h, m)
    }
}
unsafe fn dib(dc: HDC, w: usize, h: usize) -> (HBITMAP, *mut u32) {
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..zeroed() };
    let mut bits = null_mut();
    let b = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (b, bits as *mut u32)
}

struct Canvas { w: usize, h: usize, px: Vec<u8> }
impl Canvas {
    fn over(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let o = (y as usize * self.w + x as usize) * 4;
        for n in 0..4 { self.px[o + n] = (c[n] as u32 + self.px[o + n] as u32 * (255 - c[3] as u32) / 255).min(255) as u8; }
    }
    fn panel(&mut self, r: f32, border: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        for y in 0..self.h { for x in 0..self.w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (qx, qy) = ((px - w / 2.0).abs() - w / 2.0 + r, (py - h / 2.0).abs() - h / 2.0 + r);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let (a, inner) = ((0.5 - d).clamp(0.0, 1.0), (0.5 - d - border).clamp(0.0, 1.0));
            let mix = |o: f32, i: f32| ((o + (i - o) * inner) * a) as u8;
            self.over(x as i32, y as i32, [mix(255.0, 92.0), mix(255.0, 54.0), mix(255.0, 38.0), mix(255.0, 240.0).max((a * 235.0) as u8)]);
        } }
    }
    fn text(&mut self, x: i32, y: i32, t: &(usize, usize, Vec<u8>)) {
        for j in 0..t.1 { for i in 0..t.0 { let a = t.2[j * t.0 + i]; if a > 0 { self.over(x + i as i32, y + j as i32, [a; 4]); } } }
    }
    fn image(&mut self, x: i32, y: i32, n: usize, im: &[u8]) {
        for (i, c) in im.chunks_exact(4).enumerate() { self.over(x + (i % n) as i32, y + (i / n) as i32, [c[0], c[1], c[2], c[3]]); }
    }
}

fn head(ch: usize, n: usize) -> Vec<u8> {
    let src = sprite::idle(ch);
    let (x0, y0, s) = (55.0, 48.0, 225.0 / n as f32);
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n { for x in 0..n {
        let (ax, ay) = ((x0 + x as f32 * s) as usize, (y0 + y as f32 * s) as usize);
        let (bx, by) = ((x0 + (x + 1) as f32 * s) as usize, (y0 + (y + 1) as f32 * s) as usize);
        let (mut acc, mut c) = ([0u32; 4], 0);
        for j in ay..by.max(ay + 1) { for i in ax..bx.max(ax + 1) { let o = (j * sprite::W + i) * 4; for q in 0..4 { acc[q] += src[o + q] as u32; } c += 1; } }
        out.extend(acc.iter().map(|v| (v / c) as u8));
    } }
    out
}

impl Hud {
    pub fn new(k: f32) -> Hud {
        let n = (52.0 * k) as usize;
        let hwnd = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, wide("ChibiSnowLayer").as_ptr(), wide("ChibiSnow score").as_ptr(),
            WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null()) };
        Hud { hwnd: hwnd as isize, k, heads: (0..4).map(|c| head(c, n)).collect(), head: n, shown: String::new() }
    }
    /// who: хто грає і скільки влучань; note: час або підсумок. (cx, top): середина верхнього краю.
    pub fn show(&mut self, who: &[(usize, u32)], note: &str, cx: i32, top: i32) {
        let key = format!("{who:?}{note}{cx},{top}");
        if key == self.shown { return; }
        self.shown = key;
        let c = self.paint(who, note);
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let (bmp, bits) = dib(dc, c.w, c.h);
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits as *mut u8, c.px.len());
                let old = SelectObject(dc, bmp as _);
                let (pt, sz, zero) = (POINT { x: cx - c.w as i32 / 2, y: top + (14.0 * self.k) as i32 }, SIZE { cx: c.w as i32, cy: c.h as i32 }, POINT { x: 0, y: 0 });
                let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                UpdateLayeredWindow(self.hwnd as HWND, null_mut(), &pt, &sz, dc, &zero, 0, &bf, ULW_ALPHA);
                SelectObject(dc, old);
            }
            DeleteObject(bmp as _); DeleteDC(dc);
            ShowWindow(self.hwnd as HWND, SW_SHOWNOACTIVATE);
        }
    }
    fn paint(&self, who: &[(usize, u32)], note: &str) -> Canvas {
        let k = self.k;
        let (pad, gap) = ((16.0 * k) as i32, (8.0 * k) as i32);
        let n = self.head as i32;
        let note = text(note, (22.0 * k) as i32);
        let nums: Vec<_> = who.iter().map(|w| text(&w.1.to_string(), (26.0 * k) as i32)).collect();
        let cell = n + gap + (36.0 * k) as i32;
        let row = cell * who.len() as i32;
        let (w, h) = (row.max(note.0 as i32) + pad * 2, n + note.1 as i32 + pad + gap);
        let mut c = Canvas { w: w as usize, h: h as usize, px: vec![0; (w * h * 4) as usize] };
        c.panel(16.0 * k, 3.0 * k);
        for (i, (&(ch, _), t)) in who.iter().zip(&nums).enumerate() {
            let x = (w - row) / 2 + cell * i as i32;
            c.image(x, pad / 2, self.head, &self.heads[ch]);
            c.text(x + n + gap / 2, pad / 2 + (n - t.1 as i32) / 2, t);
        }
        c.text((w - note.0 as i32) / 2, pad / 2 + n + gap / 2, &note);
        c
    }
}
impl Drop for Hud { fn drop(&mut self) { unsafe { DestroyWindow(self.hwnd as HWND); } } }

/// Картинка для перегляду: HUD_PREVIEW=шлях.png cargo test hud
#[test]
fn hud_paints() {
    let h = Hud { hwnd: 0, k: 1.0, heads: (0..4).map(|c| head(c, 52)).collect(), head: 52, shown: String::new() };
    let c = h.paint(&[(0, 3), (1, 12), (2, 7), (3, 0)], "Перемогла Нацукі! Новий рекорд: 12 · 夏树");
    assert!(c.px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "альфа має бути домножена");
    assert!(c.px.chunks(4).filter(|p| p[2] > 200).count() > 500);
    if let Some(p) = std::env::var_os("HUD_PREVIEW") {
        let out: Vec<u8> = c.px.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let mut e = png::Encoder::new(std::fs::File::create(p).unwrap(), c.w as u32, c.h as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&out).unwrap();
    }
}

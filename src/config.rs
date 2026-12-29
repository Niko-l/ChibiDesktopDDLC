//! Налаштування: простий текстовий файл у %APPDATA%\ChibiSnow\config.txt
use crate::lang::Lang;
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Desktop, Panel }

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub lang: Lang,
    pub chars: [bool; 4],
    pub mode: Mode,
    pub size: u32,
    pub speed: u32,
    pub pause_fullscreen: bool,
    /// Ховати все, коли на моніторі чібі є розгорнуте вікно.
    pub hide_maximized: bool,
    /// Програми (ім'я exe малими літерами), за якими чібі ховаються.
    pub hide: Vec<String>,
    /// Чібі самі зрідка кидають сніжки, коли є сніг.
    pub casual: bool,
    /// Тихо оновлюватися з GitHub.
    pub update: bool,
    /// 0: немає, 1: легкий, 2: звичайний, 3: сильний.
    pub snow: usize,
    /// Монітори, на яких сніг вимкнено.
    pub off: Vec<String>,
    /// Рекорд раунду: персонаж і кількість влучань.
    pub best: Option<(usize, u32)>,
}
impl Default for Config {
    fn default() -> Self { Config { lang: Lang::En, chars: [true; 4], mode: Mode::Panel, size: 170, speed: 100, pause_fullscreen: true, hide_maximized: false, hide: vec![], casual: true, update: true, snow: 2, off: vec![], best: None } }
}
fn path() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("ChibiSnow").join("config.txt") }

impl Config {
    pub fn parse(s: &str) -> Self {
        let mut c = Config::default();
        for line in s.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "lang" => if let Some(l) = Lang::from_code(v) { c.lang = l },
                "chars" => for (i, b) in v.bytes().take(4).enumerate() { c.chars[i] = b == b'1' },
                "mode" => c.mode = if v == "desktop" { Mode::Desktop } else { Mode::Panel },
                "size" => if let Ok(n) = v.parse::<u32>() { c.size = n.clamp(80, 300) },
                "speed" => if let Ok(n) = v.parse::<u32>() { c.speed = n.clamp(25, 300) },
                "pause_fullscreen" => c.pause_fullscreen = v == "1",
                "hide_maximized" => c.hide_maximized = v == "1",
                "hide" => c.hide = v.split('|').filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect(),
                "casual" => c.casual = v == "1",
                "update" => c.update = v == "1",
                "snow" => if let Ok(n) = v.parse::<usize>() { c.snow = n.min(3) },
                "off" => c.off = v.split('|').filter(|x| !x.is_empty()).map(String::from).collect(),
                "best" => c.best = v.split_once(',').and_then(|(a, b)| Some((a.parse().ok().filter(|&a: &usize| a < 4)?, b.parse().ok()?))),
                _ => {}
            }
        }
        c
    }
    pub fn text(&self) -> String {
        let ch: String = self.chars.iter().map(|&b| if b { '1' } else { '0' }).collect();
        let best = self.best.map_or(String::new(), |(a, b)| format!("{a},{b}"));
        format!("lang={}\nchars={ch}\nmode={}\nsize={}\nspeed={}\npause_fullscreen={}\nhide_maximized={}\nhide={}\ncasual={}\nupdate={}\nsnow={}\noff={}\nbest={best}\n",
            self.lang.code(), if self.mode == Mode::Panel { "panel" } else { "desktop" }, self.size, self.speed,
            self.pause_fullscreen as u8, self.hide_maximized as u8, self.hide.join("|"), self.casual as u8, self.update as u8, self.snow, self.off.join("|"))
    }
    pub fn load() -> Self {
        if let Ok(s) = fs::read_to_string(path()) { return Self::parse(&s); }
        // Перший запуск після ChibiDesktop 1.x: беремо налаштування звідти (формат той самий).
        // Режим не переносимо: у 2.x чібі за умовчанням ходять по вікнах.
        let old = path().parent().and_then(|p| p.parent()).map(|p| p.join("ChibiDesktop").join("config.txt"));
        match old.and_then(|p| fs::read_to_string(p).ok()) {
            Some(s) => { let mut c = Self::parse(&s); c.mode = Mode::Panel; if !s.contains("lang=") { c.lang = Lang::Uk; } c }
            None => Config { lang: Lang::system(), ..Config::default() },
        }
    }
    pub fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(p, self.text());
    }
}

#[test]
fn roundtrip() {
    let c = Config { lang: Lang::Pl, chars: [true, false, true, false], mode: Mode::Desktop, size: 210, speed: 60,
        pause_fullscreen: false, hide_maximized: true, hide: vec!["a.exe".into(), "b.exe".into()], casual: false, update: false, snow: 3, off: vec!["DISPLAY2".into()], best: Some((2, 14)) };
    assert_eq!(Config::parse(&c.text()), c);
    assert_eq!(Config::parse("сміття\nsnow=abc\nbest=9,1\n"), Config::default());
}

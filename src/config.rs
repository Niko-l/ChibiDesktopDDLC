//! Налаштування: простий текстовий файл у %APPDATA%\ChibiDesktop\config.txt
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
    /// Ховати чібі, коли на основному моніторі є розгорнуте вікно.
    pub hide_maximized: bool,
    /// Програми (ім'я exe малими літерами), за якими чібі ховаються.
    pub hide: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { lang: Lang::En, chars: [true; 4], mode: Mode::Desktop, size: 170, speed: 100,
                 pause_fullscreen: true, hide_maximized: false, hide: vec!["explorer.exe".into()] }
    }
}

fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("ChibiDesktop").join("config.txt")
}

impl Config {
    pub fn parse(s: &str) -> Self {
        let mut c = Config::default();
        for line in s.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "lang" => if let Some(l) = Lang::from_code(v) { c.lang = l },
                "chars" => for (i, b) in v.bytes().take(4).enumerate() { c.chars[i] = b == b'1' },
                "mode" => c.mode = if v == "panel" { Mode::Panel } else { Mode::Desktop },
                "size" => if let Ok(n) = v.parse::<u32>() { c.size = n.clamp(80, 300) },
                "speed" => if let Ok(n) = v.parse::<u32>() { c.speed = n.clamp(25, 300) },
                "pause_fullscreen" => c.pause_fullscreen = v == "1",
                "hide_maximized" => c.hide_maximized = v == "1",
                "hide" => c.hide = v.split('|').filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect(),
                _ => {}
            }
        }
        c
    }
    pub fn text(&self) -> String {
        let ch: String = self.chars.iter().map(|&b| if b { '1' } else { '0' }).collect();
        format!("lang={}\nchars={ch}\nmode={}\nsize={}\nspeed={}\npause_fullscreen={}\nhide_maximized={}\nhide={}\n",
            self.lang.code(), if self.mode == Mode::Panel { "panel" } else { "desktop" }, self.size, self.speed,
            self.pause_fullscreen as u8, self.hide_maximized as u8, self.hide.join("|"))
    }
    pub fn load() -> Self { 
        let Ok(s) = fs::read_to_string(path()) else { return Config::default() };
        let mut c = Self::parse(&s);
        // Версія 1.0 мала лише українське меню: не змінюємо мову тим, хто нею користувався.
        if !s.contains("lang=") { c.lang = Lang::Uk; }
        c
    }
    pub fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(p, self.text());
    }
}

#[test]
fn roundtrip() {
    let c = Config { lang: Lang::Pl, chars: [true, false, true, false], mode: Mode::Panel, size: 210, speed: 160,
                     pause_fullscreen: false, hide_maximized: true, hide: vec!["a.exe".into(), "b.exe".into()] };
    assert_eq!(Config::parse(&c.text()), c);
    assert_eq!(Config::parse("сміття\nsize=abc\n"), Config::default());
    assert!(Config::parse("hide=\n").hide.is_empty());
}
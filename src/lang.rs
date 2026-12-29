//! Переклади: EN, UA, CH, PL. Під час першого запуску береться мова Windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang { En, Uk, Zh, Pl }

pub const ALL: [(Lang, &str, &str); 4] = [
    (Lang::En, "en", "English (EN)"), (Lang::Uk, "uk", "Українська (UA)"), (Lang::Zh, "zh", "中文 (CH)"), (Lang::Pl, "pl", "Polski (PL)")];

pub struct Text {
    pub names: [&'static str; 4], pub levels: [&'static str; 4],
    pub tip: &'static str, pub play: &'static str, pub stop: &'static str, pub casual: &'static str, pub snow: &'static str, pub clear: &'static str, pub monitors: &'static str, pub main: &'static str,
    pub chars: &'static str, pub language: &'static str, pub best: &'static str, pub about: &'static str, pub exit: &'static str,
    pub sizes: [&'static str; 4], pub speeds: [&'static str; 3],
    pub all: &'static str, pub place: &'static str, pub desktop: &'static str, pub panel: &'static str, pub hide: &'static str, pub hide_note: &'static str, pub explorer: &'static str, pub size: &'static str, pub speed: &'static str, pub pause: &'static str, pub maximized: &'static str, pub auto: &'static str, pub update: &'static str,
    pub winner: &'static str, pub draw: &'static str, pub record: &'static str, pub about_text: &'static str,
}

static EN: Text = Text {
    names: ["Sayori", "Natsuki", "Yuri", "Monika"], levels: ["Off", "Light", "Steady", "Heavy"],
    tip: "Snow and chibis", play: "Start snowball fight", stop: "Stop the fight", casual: "Throw snowballs on their own", snow: "Snowfall", clear: "Clear snow", monitors: "Monitors", main: "main",
    chars: "Characters", language: "Language", best: "Record", about: "About", exit: "Exit",
    winner: "Winner", draw: "Draw", record: "New record!",
    sizes: ["Small", "Medium", "Large", "Extra large"], speeds: ["Slow", "Normal", "Fast"],
    all: "All", place: "Where they walk", desktop: "Desktop (below all windows)", panel: "Taskbar and windows", hide: "Hide behind…", hide_note: "Works in “Taskbar and windows” mode", explorer: "File Explorer", size: "Size", speed: "Speed", pause: "Turn off while a fullscreen app is running", maximized: "Hide when a window is maximized", auto: "Start with Windows", update: "Update automatically",
    about_text: "Unofficial free fan-made game, not affiliated with Team Salvato.\nCharacters: Doki Doki Literature Club! © Team Salvato",
};
static UK: Text = Text {
    names: ["Сайорі", "Нацукі", "Юрі", "Моніка"], levels: ["Вимкнено", "Легкий", "Звичайний", "Сильний"],
    tip: "Сніг і чібі", play: "Почати бій сніжками", stop: "Зупинити бій", casual: "Самі кидаються сніжками", snow: "Снігопад", clear: "Прибрати сніг", monitors: "Монітори", main: "основний",
    chars: "Персонажі", language: "Мова / Language", best: "Рекорд", about: "Про гру", exit: "Вийти",
    winner: "Перемога", draw: "Нічия", record: "Новий рекорд!",
    sizes: ["Малий", "Середній", "Великий", "Дуже великий"], speeds: ["Повільно", "Звичайно", "Швидко"],
    all: "Усі", place: "Де ходять", desktop: "Робочий стіл (під усіма вікнами)", panel: "Панель завдань і вікна", hide: "Ховатися за…", hide_note: "Діє в режимі «Панель завдань і вікна»", explorer: "Провідник", size: "Розмір", speed: "Швидкість", pause: "Вимикати під час повноекранних програм", maximized: "Ховати, коли вікно розгорнуте на весь екран", auto: "Запускати разом із Windows", update: "Оновлювати автоматично",
    about_text: "Неофіційна безкоштовна фанатська гра, не пов'язана з Team Salvato.\nПерсонажі: Doki Doki Literature Club! © Team Salvato",
};
static ZH: Text = Text {
    names: ["纱世里", "夏树", "优里", "莫妮卡"], levels: ["关闭", "小雪", "中雪", "大雪"],
    tip: "雪与Q版角色", play: "开始打雪仗", stop: "停止打雪仗", casual: "自动互扔雪球", snow: "降雪", clear: "清除积雪", monitors: "显示器", main: "主显示器",
    chars: "角色", language: "语言 / Language", best: "纪录", about: "关于", exit: "退出",
    winner: "获胜", draw: "平局", record: "新纪录!",
    sizes: ["小", "中", "大", "特大"], speeds: ["慢", "正常", "快"],
    all: "全部", place: "活动区域", desktop: "桌面(在所有窗口下方)", panel: "任务栏和窗口", hide: "躲在这些程序后面…", hide_note: "仅在“任务栏和窗口”模式下有效", explorer: "文件资源管理器", size: "大小", speed: "速度", pause: "运行全屏程序时关闭", maximized: "窗口最大化时隐藏", auto: "开机时启动", update: "自动更新",
    about_text: "非官方免费粉丝游戏,与 Team Salvato 无关。\n角色:Doki Doki Literature Club! © Team Salvato",
};
static PL: Text = Text {
    names: ["Sayori", "Natsuki", "Yuri", "Monika"], levels: ["Wyłączone", "Lekkie", "Zwykłe", "Mocne"],
    tip: "Śnieg i chibi", play: "Rozpocznij bitwę na śnieżki", stop: "Zatrzymaj bitwę", casual: "Same rzucają się śnieżkami", snow: "Opady śniegu", clear: "Usuń śnieg", monitors: "Monitory", main: "główny",
    chars: "Postacie", language: "Język / Language", best: "Rekord", about: "O grze", exit: "Zakończ",
    winner: "Wygrywa", draw: "Remis", record: "Nowy rekord!",
    sizes: ["Mały", "Średni", "Duży", "Bardzo duży"], speeds: ["Wolno", "Normalnie", "Szybko"],
    all: "Wszystkie", place: "Gdzie chodzą", desktop: "Pulpit (pod wszystkimi oknami)", panel: "Pasek zadań i okna", hide: "Chowaj się za…", hide_note: "Działa w trybie „Pasek zadań i okna”", explorer: "Eksplorator plików", size: "Rozmiar", speed: "Szybkość", pause: "Wyłączaj podczas działania programów pełnoekranowych", maximized: "Ukrywaj, gdy okno jest zmaksymalizowane", auto: "Uruchamiaj z systemem Windows", update: "Aktualizuj automatycznie",
    about_text: "Nieoficjalna darmowa gra fanowska, niezwiązana z Team Salvato.\nPostacie: Doki Doki Literature Club! © Team Salvato",
};

impl Lang {
    pub fn text(self) -> &'static Text { match self { Lang::En => &EN, Lang::Uk => &UK, Lang::Zh => &ZH, Lang::Pl => &PL } }
    pub fn code(self) -> &'static str { ALL.iter().find(|l| l.0 == self).unwrap().1 }
    pub fn from_code(s: &str) -> Option<Lang> { ALL.iter().find(|l| l.1 == s).map(|l| l.0) }
    pub fn system() -> Lang {
        match unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff { 0x22 => Lang::Uk, 0x04 => Lang::Zh, 0x15 => Lang::Pl, _ => Lang::En }
    }
}

#[test]
fn codes_roundtrip() {
    for (l, c, _) in ALL { assert_eq!(Lang::from_code(c), Some(l)); assert_eq!(l.code(), c); assert!(l.text().tip.encode_utf16().count() < 127); }
}

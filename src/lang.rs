//! Переклади меню: EN (типова), UA, CH, PL.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang { En, Uk, Zh, Pl }

pub const ALL: [(Lang, &str, &str); 4] = [
    (Lang::En, "en", "English (EN)"), (Lang::Uk, "uk", "Українська (UA)"), (Lang::Zh, "zh", "中文 (CH)"), (Lang::Pl, "pl", "Polski (PL)")];

pub struct Text {
    pub names: [&'static str; 4], pub sizes: [&'static str; 4], pub speeds: [&'static str; 3],
    pub tip: &'static str, pub chars: &'static str, pub all: &'static str,
    pub place: &'static str, pub desktop: &'static str, pub panel: &'static str,
    pub hide: &'static str, pub hide_note: &'static str, pub explorer: &'static str,
    pub size: &'static str, pub speed: &'static str, pub language: &'static str, pub pause: &'static str, pub maximized: &'static str,
    pub auto: &'static str, pub about: &'static str, pub exit: &'static str, pub about_text: &'static str,
}

static EN: Text = Text {
    names: ["Sayori", "Natsuki", "Yuri", "Monika"], sizes: ["Small", "Medium", "Large", "Extra large"], speeds: ["Slow", "Normal", "Fast"],
    tip: "Desktop chibis", chars: "Characters", all: "All",
    place: "Where they walk", desktop: "Desktop (below all windows)", panel: "Taskbar and windows",
    hide: "Hide behind…", hide_note: "Works in “Taskbar and windows” mode", explorer: "File Explorer",
    size: "Size", speed: "Speed", language: "Language", pause: "Turn off while a fullscreen app is running", maximized: "Hide when a window is maximized",
    auto: "Start with Windows", about: "About", exit: "Exit",
    about_text: "Unofficial fan-made app, not affiliated with Team Salvato.\nCharacters: Doki Doki Literature Club! © Team Salvato",
};
static UK: Text = Text {
    names: ["Сайорі", "Нацукі", "Юрі", "Моніка"], sizes: ["Малий", "Середній", "Великий", "Дуже великий"], speeds: ["Повільно", "Звичайно", "Швидко"],
    tip: "Чібі на робочому столі", chars: "Персонажі", all: "Усі",
    place: "Де ходять", desktop: "Робочий стіл (під усіма вікнами)", panel: "Панель завдань і вікна",
    hide: "Ховатися за…", hide_note: "Діє в режимі «Панель завдань і вікна»", explorer: "Провідник",
    size: "Розмір", speed: "Швидкість", language: "Мова / Language", pause: "Вимикати під час повноекранних програм", maximized: "Ховати, коли вікно розгорнуте на весь екран",
    auto: "Запускати разом із Windows", about: "Про програму", exit: "Вийти",
    about_text: "Неофіційна фанатська програма, не пов'язана з Team Salvato.\nПерсонажі: Doki Doki Literature Club! © Team Salvato",
};
static ZH: Text = Text {
    names: ["纱世里", "夏树", "优里", "莫妮卡"], sizes: ["小", "中", "大", "特大"], speeds: ["慢", "正常", "快"],
    tip: "桌面Q版角色", chars: "角色", all: "全部",
    place: "活动区域", desktop: "桌面(在所有窗口下方)", panel: "任务栏和窗口",
    hide: "躲在这些程序后面…", hide_note: "仅在“任务栏和窗口”模式下有效", explorer: "文件资源管理器",
    size: "大小", speed: "速度", language: "语言 / Language", pause: "运行全屏程序时关闭", maximized: "窗口最大化时隐藏",
    auto: "开机时启动", about: "关于", exit: "退出",
    about_text: "非官方粉丝作品,与 Team Salvato 无关。\n角色:Doki Doki Literature Club! © Team Salvato",
};
static PL: Text = Text {
    names: ["Sayori", "Natsuki", "Yuri", "Monika"], sizes: ["Mały", "Średni", "Duży", "Bardzo duży"], speeds: ["Wolno", "Normalnie", "Szybko"],
    tip: "Chibi na pulpicie", chars: "Postacie", all: "Wszystkie",
    place: "Gdzie chodzą", desktop: "Pulpit (pod wszystkimi oknami)", panel: "Pasek zadań i okna",
    hide: "Chowaj się za…", hide_note: "Działa w trybie „Pasek zadań i okna”", explorer: "Eksplorator plików",
    size: "Rozmiar", speed: "Szybkość", language: "Język / Language", pause: "Wyłączaj podczas działania programów pełnoekranowych", maximized: "Ukrywaj, gdy okno jest zmaksymalizowane",
    auto: "Uruchamiaj z systemem Windows", about: "O programie", exit: "Zakończ",
    about_text: "Nieoficjalny program fanowski, niezwiązany z Team Salvato.\nPostacie: Doki Doki Literature Club! © Team Salvato",
};

impl Lang {
    pub fn text(self) -> &'static Text { match self { Lang::En => &EN, Lang::Uk => &UK, Lang::Zh => &ZH, Lang::Pl => &PL } }
    pub fn code(self) -> &'static str { ALL.iter().find(|l| l.0 == self).unwrap().1 }
    pub fn from_code(s: &str) -> Option<Lang> { ALL.iter().find(|l| l.1 == s).map(|l| l.0) }
}

#[test]
fn codes_roundtrip() {
    for (l, c, _) in ALL { assert_eq!(Lang::from_code(c), Some(l)); assert_eq!(l.code(), c); assert!(l.text().tip.encode_utf16().count() < 127); }
}
//! UI texts in 4 languages: English, Latvian, Russian, Ukrainian.
//! Every key has all 4 texts (checked by a unit test).

use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En = 0,
    Lv = 1,
    Ru = 2,
    Uk = 3,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Lv, Lang::Ru, Lang::Uk];
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Lv => "lv",
            Lang::Ru => "ru",
            Lang::Uk => "uk",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Lv => "Latviešu",
            Lang::Ru => "Русский",
            Lang::Uk => "Українська",
        }
    }
    pub fn from_code(s: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(s.trim()))
    }
    /// Windows UI language id (LANGID primary part) → our language; English when unknown.
    pub fn from_langid(id: u16) -> Lang {
        match id & 0x3ff {
            0x26 => Lang::Lv,
            0x19 => Lang::Ru,
            0x22 => Lang::Uk,
            _ => Lang::En,
        }
    }
}

thread_local! {
    static CUR: Cell<Lang> = const { Cell::new(Lang::En) };
}

pub fn set_lang(l: Lang) {
    CUR.with(|c| c.set(l));
}

pub fn lang() -> Lang {
    CUR.with(|c| c.get())
}

/// Text for `key` in the current language (the key itself if it is unknown).
pub fn t(key: &str) -> &'static str {
    tl(key, lang())
}

pub fn tl(key: &str, l: Lang) -> &'static str {
    match TABLE.iter().find(|(k, _)| *k == key) {
        Some((_, v)) => v[l as usize],
        None => Box::leak(key.to_string().into_boxed_str()),
    }
}

/// Short weekday name, 0 = Monday.
pub fn weekday(i: usize) -> &'static str {
    const K: [&str; 7] = ["wd_mon", "wd_tue", "wd_wed", "wd_thu", "wd_fri", "wd_sat", "wd_sun"];
    t(K[i % 7])
}

pub static TABLE: &[(&str, [&str; 4])] = &[
    ("app_title", ["Wallpapers", "Wallpapers", "Wallpapers", "Wallpapers"]),
    ("preview_title", ["Wallpapers — desktop preview", "Wallpapers — darbvirsmas priekšskatījums", "Wallpapers — предпросмотр рабочего стола", "Wallpapers — попередній перегляд робочого столу"]),
    // tray / context menu
    ("menu_next", ["Next wallpaper", "Nākamais fons", "Следующие обои", "Наступні шпалери"]),
    ("menu_prev", ["Previous wallpaper", "Iepriekšējais fons", "Предыдущие обои", "Попередні шпалери"]),
    ("menu_like", ["Like (keep forever)", "Patīk (saglabāt uz visiem laikiem)", "Нравится (хранить всегда)", "Подобається (зберігати завжди)"]),
    ("menu_dislike", ["Dislike (never show again)", "Nepatīk (vairs nerādīt)", "Не нравится (больше не показывать)", "Не подобається (більше не показувати)"]),
    ("menu_pause", ["Pause changing", "Apturēt maiņu", "Приостановить смену", "Призупинити зміну"]),
    ("menu_about_pic", ["About this picture…", "Par šo attēlu…", "Об этой картинке…", "Про це зображення…"]),
    ("menu_open_folder", ["Open pictures folder", "Atvērt attēlu mapi", "Открыть папку с картинками", "Відкрити теку із зображеннями"]),
    ("menu_show_weather", ["Show weather", "Rādīt laikapstākļus", "Показывать погоду", "Показувати погоду"]),
    ("menu_show_calc", ["Show calculator", "Rādīt kalkulatoru", "Показывать калькулятор", "Показувати калькулятор"]),
    ("menu_check_update", ["Check for updates", "Pārbaudīt atjauninājumus", "Проверить обновления", "Перевірити оновлення"]),
    ("menu_settings", ["Settings…", "Iestatījumi…", "Настройки…", "Налаштування…"]),
    ("menu_exit", ["Exit", "Iziet", "Выход", "Вихід"]),
    ("menu_hide", ["Hide", "Paslēpt", "Скрыть", "Сховати"]),
    // settings window
    ("settings_title", ["Wallpapers — Settings", "Wallpapers — Iestatījumi", "Wallpapers — Настройки", "Wallpapers — Налаштування"]),
    ("tab_general", ["General", "Vispārīgi", "Общие", "Загальні"]),
    ("tab_categories", ["Categories", "Kategorijas", "Категории", "Категорії"]),
    ("tab_sources", ["Sources", "Avoti", "Источники", "Джерела"]),
    ("tab_pictures", ["Pictures", "Attēli", "Картинки", "Зображення"]),
    ("tab_weather", ["Weather", "Laikapstākļi", "Погода", "Погода"]),
    ("tab_calc", ["Calculator", "Kalkulators", "Калькулятор", "Калькулятор"]),
    ("tab_hotkeys", ["Hotkeys", "Karstie taustiņi", "Горячие клавиши", "Гарячі клавіші"]),
    ("tab_updates", ["Updates", "Atjauninājumi", "Обновления", "Оновлення"]),
    ("tab_about", ["About", "Par programmu", "О программе", "Про програму"]),
    ("btn_save", ["Save", "Saglabāt", "Сохранить", "Зберегти"]),
    ("btn_close", ["Close", "Aizvērt", "Закрыть", "Закрити"]),
    ("btn_browse", ["Browse…", "Pārlūkot…", "Обзор…", "Огляд…"]),
    ("btn_open", ["Open", "Atvērt", "Открыть", "Відкрити"]),
    ("btn_find", ["Find", "Meklēt", "Найти", "Знайти"]),
    ("btn_check", ["Check now", "Pārbaudīt tagad", "Проверить сейчас", "Перевірити зараз"]),
    ("saved", ["Settings saved to:", "Iestatījumi saglabāti:", "Настройки сохранены в:", "Налаштування збережено в:"]),
    // general
    ("lbl_language", ["Language:", "Valoda:", "Язык:", "Мова:"]),
    ("lbl_theme", ["Widget style:", "Logrīku stils:", "Стиль виджетов:", "Стиль віджетів:"]),
    ("theme_dark", ["Dark", "Tumšs", "Тёмный", "Темний"]),
    ("theme_light", ["Light", "Gaišs", "Светлый", "Світлий"]),
    ("ny_mode", ["New Year 2027: one holiday picture until 2 January", "Jaunais gads 2027: līdz 2. janvārim viens svētku attēls", "Новый год 2027: до 2 января одна праздничная картинка", "Новий рік 2027: до 2 січня одна святкова картинка"]),
    ("theme_ukraine", ["Ukraine", "Ukraina", "Украина", "Україна"]),
    ("tab_place2", ["Second place", "Otrā vieta", "Второе место", "Друге місце"]),
    ("tab_news", ["News", "Ziņas", "Новости", "Новини"]),
    ("chk_place2", ["Show a second place in the weather widget", "Rādīt otro vietu laika logrīkā", "Показывать второе место в виджете погоды", "Показувати друге місце у віджеті погоди"]),
    ("lbl_switch", ["Change the place", "Vietas maiņa", "Смена места", "Зміна місця"]),
    ("sw_manual", ["By the >> arrow only", "Tikai ar bultiņu >>", "Только стрелкой >>", "Лише стрілкою >>"]),
    ("sw_secs", ["Automatically every {n} s", "Automātiski ik pēc {n} s", "Автоматически каждые {n} с", "Автоматично кожні {n} с"]),
    ("switch_note", ["The >> arrow in the weather widget switches the place at any time. Needs a second place.", "Bultiņa >> laika logrīkā pārslēdz vietu jebkurā brīdī. Vajadzīga otrā vieta.", "Стрелка >> в виджете погоды переключает место в любой момент. Нужно второе место.", "Стрілка >> у віджеті погоди перемикає місце будь-коли. Потрібне друге місце."]),
    ("chk_anim", ["Animated weather icons (rain, snow, clouds, sun)", "Animētas laika ikonas (lietus, sniegs, mākoņi, saule)", "Анимированные значки погоды (дождь, снег, облака, солнце)", "Анімовані значки погоди (дощ, сніг, хмари, сонце)"]),
    ("chk_news", ["Show the news widget", "Rādīt ziņu logrīku", "Показывать виджет новостей", "Показувати віджет новин"]),
    ("lbl_news_countries", ["News from", "Ziņas no", "Новости из", "Новини з"]),
    ("lbl_news_lang", ["News language", "Ziņu valoda", "Язык новостей", "Мова новин"]),
    ("c_world", ["Europe and the world", "Eiropa un pasaule", "Европа и мир", "Європа і світ"]),
    ("news_title", ["News", "Ziņas", "Новости", "Новини"]),
    ("news_loading", ["Loading the news…", "Ziņas tiek ielādētas…", "Новости загружаются…", "Новини завантажуються…"]),
    ("news_note", ["Only the newest 5 headlines are shown. A click on a headline opens its page in the browser. There are no Russian pages: if a country has no news in the chosen language, English is used.", "Tiek rādītas tikai 5 jaunākās virsrakstu ziņas. Klikšķis uz virsraksta atver lapu pārlūkā. Krievu lapu nav: ja valstij nav ziņu izvēlētajā valodā, tiek izmantota angļu valoda.", "Показываются только 5 свежих заголовков. Щелчок по заголовку открывает страницу в браузере. Русских страниц нет: если у страны нет новостей на выбранном языке, берётся английский.", "Показуються лише 5 найновіших заголовків. Клік по заголовку відкриває сторінку в браузері. Російських сторінок немає: якщо в країни немає новин обраною мовою, береться англійська."]),
    ("news_min", ["min ago", "min. atpakaļ", "мин назад", "хв тому"]),
    ("news_hour", ["h ago", "st. atpakaļ", "ч назад", "год тому"]),
    ("news_day", ["d ago", "d. atpakaļ", "дн назад", "дн тому"]),
    ("menu_show_news", ["Show news", "Rādīt ziņas", "Показать новости", "Показати новини"]),
    ("chk_autostart", ["Start with Windows", "Palaist kopā ar Windows", "Запускать вместе с Windows", "Запускати разом з Windows"]),
    ("lbl_interval", ["Change wallpaper every:", "Mainīt fonu ik pēc:", "Менять обои каждые:", "Змінювати шпалери кожні:"]),
    ("int_15m", ["15 minutes", "15 minūtēm", "15 минут", "15 хвилин"]),
    ("int_30m", ["30 minutes", "30 minūtēm", "30 минут", "30 хвилин"]),
    ("int_1h", ["1 hour", "1 stundas", "1 час", "1 годину"]),
    ("int_3h", ["3 hours", "3 stundām", "3 часа", "3 години"]),
    ("int_6h", ["6 hours", "6 stundām", "6 часов", "6 годин"]),
    ("int_12h", ["12 hours", "12 stundām", "12 часов", "12 годин"]),
    ("int_1d", ["1 day (default)", "1 dienas (noklusēti)", "1 день (по умолчанию)", "1 день (типово)"]),
    ("int_2d", ["2 days", "2 dienām", "2 дня", "2 дні"]),
    ("int_3d", ["3 days", "3 dienām", "3 дня", "3 дні"]),
    ("int_7d", ["7 days", "7 dienām", "7 дней", "7 днів"]),
    ("lbl_fit", ["Picture fit:", "Attēla ietilpināšana:", "Размещение картинки:", "Розміщення зображення:"]),
    ("fit_fill", ["Fill (crop edges)", "Aizpildīt (apgriezt malas)", "Заполнить (обрезать края)", "Заповнити (обрізати краї)"]),
    ("fit_fit", ["Fit (with bars)", "Ietilpināt (ar joslām)", "Вписать (с полосами)", "Вписати (зі смугами)"]),
    ("fit_stretch", ["Stretch", "Izstiept", "Растянуть", "Розтягнути"]),
    ("fit_center", ["Center", "Centrēt", "По центру", "По центру"]),
    ("chk_offline", ["Offline mode: use saved pictures when there is no internet", "Bezsaistes režīms: bez interneta rādīt saglabātos attēlus", "Офлайн-режим: без интернета показывать сохранённые картинки", "Офлайн-режим: без інтернету показувати збережені зображення"]),
    ("grp_monitors", ["Monitors", "Monitori", "Мониторы", "Монітори"]),
    ("chk_monitors", ["Multi-monitor mode (off = same picture on all monitors)", "Vairāku monitoru režīms (izslēgts = viens attēls visos)", "Режим нескольких мониторов (выкл. = одна картинка на всех)", "Режим кількох моніторів (вимк. = одне зображення на всіх)"]),
    ("mon_each", ["Different picture on each monitor", "Katram monitoram savs attēls", "Своя картинка на каждом мониторе", "Своє зображення на кожному моніторі"]),
    ("mon_span", ["One wide picture across all monitors", "Viens plats attēls pāri visiem monitoriem", "Одна широкая картинка на все мониторы", "Одне широке зображення на всі монітори"]),
    ("mon_found", ["Found: {n} monitor(s) — {list}", "Atrasti monitori: {n} — {list}", "Найдено мониторов: {n} — {list}", "Знайдено моніторів: {n} — {list}"]),
    // categories
    ("cat_hint", ["Turn categories on or off and move the sliders. The % shows how often each kind is shown.", "Ieslēdziet vai izslēdziet kategorijas un bīdiet slīdņus. % rāda, cik bieži katrs veids tiek rādīts.", "Включайте и выключайте категории и двигайте ползунки. % показывает, как часто показывается каждый вид.", "Вмикайте й вимикайте категорії та рухайте повзунки. % показує, як часто показується кожен вид."]),
    ("cat_flowers", ["Flowers", "Ziedi", "Цветы", "Квіти"]),
    ("cat_landscapes", ["Landscapes", "Ainavas", "Пейзажи", "Пейзажі"]),
    ("cat_cities", ["Cities", "Pilsētas", "Города", "Міста"]),
    ("cat_space", ["Space", "Kosmoss", "Космос", "Космос"]),
    ("cat_sea", ["Sea", "Jūra", "Море", "Море"]),
    ("cat_mountains", ["Mountains", "Kalni", "Горы", "Гори"]),
    ("cat_forest", ["Forest", "Mežs", "Лес", "Ліс"]),
    ("cat_animals", ["Animals", "Dzīvnieki", "Животные", "Тварини"]),
    ("cat_abstract", ["Abstract", "Abstrakti", "Абстракция", "Абстракція"]),
    ("cat_cars", ["Cars", "Automašīnas", "Автомобили", "Автомобілі"]),
    ("cat_minimal", ["Minimal", "Minimālisms", "Минимализм", "Мінімалізм"]),
    ("cat_newyear", ["New Year 2027", "Jaunais gads 2027", "Новый год 2027", "Новий рік 2027"]),
    ("cat_fireworks", ["Fireworks", "Salūts", "Фейерверки", "Феєрверки"]),
    ("lbl_own_words", ["Own search words (comma separated):", "Savi meklēšanas vārdi (ar komatu):", "Свои слова для поиска (через запятую):", "Власні слова для пошуку (через кому):"]),
    // sources
    ("src_hint", ["Pictures come from the sources that are turned on.", "Attēli tiek ņemti no ieslēgtajiem avotiem.", "Картинки берутся из включённых источников.", "Зображення беруться з увімкнених джерел."]),
    ("src_bing", ["Bing — picture of the day (no key)", "Bing — dienas attēls (bez atslēgas)", "Bing — картинка дня (без ключа)", "Bing — зображення дня (без ключа)"]),
    ("src_wallhaven", ["Wallhaven — 4K by category (no key)", "Wallhaven — 4K pēc kategorijas (bez atslēgas)", "Wallhaven — 4K по категориям (без ключа)", "Wallhaven — 4K за категоріями (без ключа)"]),
    ("src_nasa", ["NASA — space pictures", "NASA — kosmosa attēli", "NASA — снимки космоса", "NASA — знімки космосу"]),
    ("src_unsplash", ["Unsplash (free personal key)", "Unsplash (bezmaksas personīgā atslēga)", "Unsplash (бесплатный личный ключ)", "Unsplash (безкоштовний особистий ключ)"]),
    ("src_pexels", ["Pexels (free personal key)", "Pexels (bezmaksas personīgā atslēga)", "Pexels (бесплатный личный ключ)", "Pexels (безкоштовний особистий ключ)"]),
    ("src_local", ["Own folder with pictures", "Sava mape ar attēliem", "Своя папка с картинками", "Власна тека із зображеннями"]),
    ("src_ai", ["AI-generated pictures", "AI ģenerēti attēli", "Картинки, созданные ИИ", "Зображення, створені ШІ"]),
    ("lbl_api_key", ["Key:", "Atslēga:", "Ключ:", "Ключ:"]),
    ("lbl_ai_provider", ["AI service:", "AI serviss:", "Сервис ИИ:", "Сервіс ШІ:"]),
    ("ai_pollinations", ["Pollinations.ai — free, no key (~2K, enlarged)", "Pollinations.ai — bez maksas, bez atslēgas (~2K, palielināts)", "Pollinations.ai — бесплатно, без ключа (~2K, увеличено)", "Pollinations.ai — безкоштовно, без ключа (~2K, збільшено)"]),
    ("ai_openai", ["OpenAI Images — own paid key", "OpenAI Images — sava maksas atslēga", "OpenAI Images — свой платный ключ", "OpenAI Images — власний платний ключ"]),
    ("ai_stability", ["Stability AI — own paid key", "Stability AI — sava maksas atslēga", "Stability AI — свой платный ключ", "Stability AI — власний платний ключ"]),
    ("lbl_ai_prompt", ["Own AI prompt (empty = made from the category):", "Savs AI uzdevums (tukšs = no kategorijas):", "Свой запрос для ИИ (пусто = по категории):", "Власний запит для ШІ (порожньо = за категорією):"]),
    ("src_google_note", ["Google has no free wallpaper service, so it cannot be a source.", "Google nav bezmaksas fona attēlu servisa, tāpēc tas nevar būt avots.", "У Google нет бесплатного сервиса обоев, поэтому он не может быть источником.", "У Google немає безкоштовного сервісу шпалер, тому він не може бути джерелом."]),
    // pictures
    ("lbl_folder", ["Pictures folder:", "Attēlu mape:", "Папка с картинками:", "Тека із зображеннями:"]),
    ("lbl_keep_days", ["Delete pictures older than (days, 0 = never):", "Dzēst attēlus, kas vecāki par (dienas, 0 = nekad):", "Удалять картинки старше (дней, 0 = никогда):", "Видаляти зображення, старші за (днів, 0 = ніколи):"]),
    ("lbl_size_limit", ["Folder size limit (MB, 0 = no limit):", "Mapes izmēra limits (MB, 0 = bez limita):", "Лимит размера папки (МБ, 0 = без лимита):", "Ліміт розміру теки (МБ, 0 = без ліміту):"]),
    ("pics_note", ["Liked ★ pictures (subfolder \"Liked\") and the picture on the screen now are never deleted.", "Patīkamie ★ attēli (apakšmape \"Liked\") un pašreizējais attēls netiek dzēsti nekad.", "Понравившиеся ★ картинки (подпапка \"Liked\") и текущая картинка никогда не удаляются.", "Улюблені ★ зображення (підтека \"Liked\") і поточне зображення ніколи не видаляються."]),
    ("pics_stats", ["Now in the folder: {n} pictures, {mb} MB, {liked} liked", "Mapē tagad: {n} attēli, {mb} MB, {liked} patīk", "Сейчас в папке: {n} картинок, {mb} МБ, понравившихся: {liked}", "Зараз у теці: {n} зображень, {mb} МБ, улюблених: {liked}"]),
    // weather
    ("chk_weather", ["Show weather", "Rādīt laikapstākļus", "Показывать погоду", "Показувати погоду"]),
    ("lbl_location", ["Location:", "Atrašanās vieta:", "Местоположение:", "Місцезнаходження:"]),
    ("loc_auto", ["Automatic (Windows location or internet address)", "Automātiski (Windows atrašanās vieta vai interneta adrese)", "Автоматически (геолокация Windows или интернет-адрес)", "Автоматично (геолокація Windows або інтернет-адреса)"]),
    ("loc_manual", ["Choose country and city:", "Izvēlēties valsti un pilsētu:", "Выбрать страну и город:", "Вибрати країну та місто:"]),
    ("lbl_country", ["Country:", "Valsts:", "Страна:", "Країна:"]),
    ("lbl_city", ["City:", "Pilsēta:", "Город:", "Місто:"]),
    ("c_lv", ["Latvia", "Latvija", "Латвия", "Латвія"]),
    ("c_lt", ["Lithuania", "Lietuva", "Литва", "Литва"]),
    ("c_ee", ["Estonia", "Igaunija", "Эстония", "Естонія"]),
    ("c_ua", ["Ukraine", "Ukraina", "Украина", "Україна"]),
    ("c_fi", ["Finland", "Somija", "Финляндия", "Фінляндія"]),
    ("c_de", ["Germany", "Vācija", "Германия", "Німеччина"]),
    ("c_pl", ["Poland", "Polija", "Польша", "Польща"]),
    ("c_se", ["Sweden", "Zviedrija", "Швеция", "Швеція"]),
    ("lbl_units", ["Temperature:", "Temperatūra:", "Температура:", "Температура:"]),
    ("units_c", ["Celsius (°C)", "Celsija (°C)", "Цельсий (°C)", "Цельсій (°C)"]),
    ("units_f", ["Fahrenheit (°F)", "Fārenheita (°F)", "Фаренгейт (°F)", "Фаренгейт (°F)"]),
    ("lbl_view", ["Show:", "Rādīt:", "Показывать:", "Показувати:"]),
    ("view_days", ["Forecast for days", "Prognoze pa dienām", "Прогноз по дням", "Прогноз по днях"]),
    ("view_daynight", ["Day / night", "Diena / nakts", "День / ночь", "День / ніч"]),
    ("lbl_days", ["Days:", "Dienas:", "Дней:", "Днів:"]),
    ("lbl_place", ["Where:", "Kur:", "Где:", "Де:"]),
    ("place_widget", ["Widget on the desktop", "Logrīks uz darbvirsmas", "Виджет на рабочем столе", "Віджет на робочому столі"]),
    ("place_picture", ["Drawn on the wallpaper", "Uzzīmēts uz fona attēla", "Нарисовано на обоях", "Намальовано на шпалерах"]),
    ("lbl_transparency", ["Transparency:", "Caurspīdīgums:", "Прозрачность:", "Прозорість:"]),
    ("lbl_size", ["Size:", "Izmērs:", "Размер:", "Розмір:"]),
    ("size_note", ["Or drag the bottom-right corner of the widget, or Ctrl + mouse wheel over it.",
                   "Vai velciet logrīka apakšējo labo stūri, vai Ctrl + peles ritenis virs tā.",
                   "Или тяните правый нижний угол виджета, или Ctrl + колесо мыши над ним.",
                   "Або тягніть правий нижній кут віджета, або Ctrl + коліщатко миші над ним."]),
    ("chk_dim", ["Easier reading: darken the picture under the widgets", "Vieglāka lasīšana: aptumšot attēlu zem logrīkiem", "Удобное чтение: затемнять картинку под виджетами", "Зручне читання: затемнювати зображення під віджетами"]),
    ("chk_click_through", ["Click-through (the mouse goes through the widget)", "Caurklikšķis (pele iet cauri logrīkam)", "Сквозной клик (мышь проходит сквозь виджет)", "Наскрізний клік (миша проходить крізь віджет)"]),
    // calculator
    ("chk_calc", ["Show calculator", "Rādīt kalkulatoru", "Показывать калькулятор", "Показувати калькулятор"]),
    ("lbl_last_result", ["Last saved result:", "Pēdējais saglabātais rezultāts:", "Последний сохранённый результат:", "Останній збережений результат:"]),
    ("calc_note", ["Works like the Windows calculator: click the buttons or type on the keyboard (0–9 + − * / % Enter, Backspace, Esc, Delete). Ctrl+C copies the value, Ctrl+V pastes and calculates an expression. Only the last result is saved. Click the value to copy it.", "Darbojas kā Windows kalkulators: spiediet pogas vai rakstiet ar tastatūru (0–9 + − * / % Enter, Backspace, Esc, Delete). Ctrl+C nokopē vērtību, Ctrl+V ielīmē un aprēķina izteiksmi. Saglabā tikai pēdējo rezultātu. Klikšķis uz vērtības to nokopē.", "Работает как калькулятор Windows: нажимайте кнопки или вводите с клавиатуры (0–9 + − * / % Enter, Backspace, Esc, Delete). Ctrl+C копирует значение, Ctrl+V вставляет и считает выражение. Сохраняется только последний результат. Клик по значению копирует его.", "Працює як калькулятор Windows: натискайте кнопки або вводьте з клавіатури (0–9 + − * / % Enter, Backspace, Esc, Delete). Ctrl+C копіює значення, Ctrl+V вставляє й обчислює вираз. Зберігається лише останній результат. Клік по значенню копіює його."]),
    ("calc_title", ["Calculator", "Kalkulators", "Калькулятор", "Калькулятор"]),
    ("calc_copied", ["Copied", "Nokopēts", "Скопировано", "Скопійовано"]),
    ("calc_error", ["Error", "Kļūda", "Ошибка", "Помилка"]),
    // hotkeys
    ("hk_hint", ["Click a box and press the new key combination. Untick to turn a hotkey off.", "Noklikšķiniet lodziņā un nospiediet jauno taustiņu kombināciju. Noņemiet ķeksi, lai izslēgtu.", "Щёлкните в поле и нажмите новое сочетание клавиш. Снимите флажок, чтобы выключить.", "Клацніть у полі й натисніть нове поєднання клавіш. Зніміть позначку, щоб вимкнути."]),
    ("hk_next", ["Next wallpaper", "Nākamais fons", "Следующие обои", "Наступні шпалери"]),
    ("hk_calc", ["Show / hide calculator", "Rādīt / slēpt kalkulatoru", "Показать / скрыть калькулятор", "Показати / сховати калькулятор"]),
    ("hk_weather", ["Show / hide weather", "Rādīt / slēpt laikapstākļus", "Показать / скрыть погоду", "Показати / сховати погоду"]),
    ("hk_like", ["Like current picture", "Patīk pašreizējais attēls", "Нравится текущая картинка", "Подобається поточне зображення"]),
    ("hk_conflict", ["This key combination is already used by another program:", "Šo taustiņu kombināciju jau izmanto cita programma:", "Это сочетание клавиш уже занято другой программой:", "Це поєднання клавіш уже зайняте іншою програмою:"]),
    // updates
    ("lbl_update_mode", ["When a new version exists:", "Kad ir jauna versija:", "Когда есть новая версия:", "Коли є нова версія:"]),
    ("upd_ask", ["Ask me before installing", "Jautāt pirms instalēšanas", "Спросить перед установкой", "Запитати перед встановленням"]),
    ("upd_auto", ["Install automatically", "Instalēt automātiski", "Устанавливать автоматически", "Встановлювати автоматично"]),
    ("upd_off", ["Do not check", "Nepārbaudīt", "Не проверять", "Не перевіряти"]),
    ("lbl_version", ["Installed version:", "Instalētā versija:", "Установленная версия:", "Встановлена версія:"]),
    ("lbl_last_check", ["Last check:", "Pēdējā pārbaude:", "Последняя проверка:", "Остання перевірка:"]),
    ("never", ["never", "nekad", "никогда", "ніколи"]),
    ("upd_source", ["Updates come from GitHub Releases. Each file is checked (SHA-256 + signature) before it is installed. Settings and pictures are kept.", "Atjauninājumi nāk no GitHub Releases. Katru failu pārbauda (SHA-256 + paraksts) pirms instalēšanas. Iestatījumi un attēli paliek.", "Обновления приходят из GitHub Releases. Каждый файл проверяется (SHA-256 + подпись) перед установкой. Настройки и картинки сохраняются.", "Оновлення надходять із GitHub Releases. Кожен файл перевіряється (SHA-256 + підпис) перед встановленням. Налаштування та зображення зберігаються."]),
    ("upd_found_title", ["Update available", "Pieejams atjauninājums", "Доступно обновление", "Доступне оновлення"]),
    ("upd_found_text", ["Wallpapers {v} is available.\n\nWhat's new:\n{notes}\n\nInstall now?", "Pieejama Wallpapers {v}.\n\nJaunumi:\n{notes}\n\nInstalēt tagad?", "Доступна Wallpapers {v}.\n\nЧто нового:\n{notes}\n\nУстановить сейчас?", "Доступна Wallpapers {v}.\n\nЩо нового:\n{notes}\n\nВстановити зараз?"]),
    // about
    ("about_text", ["Wallpapers — HD/4K wallpapers, weather and a calculator on your desktop.\r\n\r\nVersion {v}\r\n\r\nPictures: Bing, Wallhaven, NASA APOD, Unsplash, Pexels, AI (Pollinations.ai). Weather: Open-Meteo.com. Location by internet address: ipapi.co.\r\nEach picture belongs to its author; see \"About this picture\".\r\nFree software: GNU GPL v3 or later.\r\n\r\nSettings and log files:", "Wallpapers — HD/4K fona attēli, laikapstākļi un kalkulators uz darbvirsmas.\r\n\r\nVersija {v}\r\n\r\nAttēli: Bing, Wallhaven, NASA APOD, Unsplash, Pexels, AI (Pollinations.ai). Laikapstākļi: Open-Meteo.com. Atrašanās vieta pēc interneta adreses: ipapi.co.\r\nKatrs attēls pieder tā autoram; skatiet \"Par šo attēlu\".\r\nBrīva programmatūra: GNU GPL v3 vai jaunāka.\r\n\r\nIestatījumu un žurnāla faili:", "Wallpapers — обои HD/4K, погода и калькулятор на рабочем столе.\r\n\r\nВерсия {v}\r\n\r\nКартинки: Bing, Wallhaven, NASA APOD, Unsplash, Pexels, ИИ (Pollinations.ai). Погода: Open-Meteo.com. Место по интернет-адресу: ipapi.co.\r\nКаждая картинка принадлежит своему автору; см. «Об этой картинке».\r\nСвободная программа: GNU GPL v3 или новее.\r\n\r\nФайлы настроек и журнала:", "Wallpapers — шпалери HD/4K, погода й калькулятор на робочому столі.\r\n\r\nВерсія {v}\r\n\r\nЗображення: Bing, Wallhaven, NASA APOD, Unsplash, Pexels, ШІ (Pollinations.ai). Погода: Open-Meteo.com. Місце за інтернет-адресою: ipapi.co.\r\nКожне зображення належить своєму автору; див. «Про це зображення».\r\nВільна програма: GNU GPL v3 або новіша.\r\n\r\nФайли налаштувань і журналу:"]),
    // weather widget
    ("w_feels", ["Feels like", "Jūtas kā", "Ощущается как", "Відчувається як"]),
    ("w_today", ["Today", "Šodien", "Сегодня", "Сьогодні"]),
    ("w_tonight", ["Tonight", "Naktī", "Ночью", "Уночі"]),
    ("w_wind", ["Wind", "Vējš", "Ветер", "Вітер"]),
    ("w_cloudy", ["Cloudy", "Mākoņains", "Облачно", "Хмарно"]),
    ("w_snow", ["Snow", "Sniegs", "Снег", "Сніг"]),
    ("w_sunny", ["Sunny", "Saulains", "Солнечно", "Сонячно"]),
    ("w_rain", ["Rain", "Lietus", "Дождь", "Дощ"]),
    ("w_partly", ["Partly cloudy", "Daļēji mākoņains", "Переменная облачность", "Мінлива хмарність"]),
    ("w_clear_night", ["Clear", "Skaidrs", "Ясно", "Ясно"]),
    ("wd_mon", ["Mon", "P", "Пн", "Пн"]),
    ("wd_tue", ["Tue", "O", "Вт", "Вт"]),
    ("wd_wed", ["Wed", "T", "Ср", "Ср"]),
    ("wd_thu", ["Thu", "C", "Чт", "Чт"]),
    ("wd_fri", ["Fri", "Pk", "Пт", "Пт"]),
    ("wd_sat", ["Sat", "S", "Сб", "Сб"]),
    ("wd_sun", ["Sun", "Sv", "Вс", "Нд"]),
    // picture info / messages
    ("info_category", ["Category", "Kategorija", "Категория", "Категорія"]),
    ("info_source", ["Source", "Avots", "Источник", "Джерело"]),
    ("info_author", ["Author", "Autors", "Автор", "Автор"]),
    ("info_what", ["What", "Kas", "Что", "Що"]),
    ("info_place", ["Place", "Vieta", "Место", "Місце"]),
    ("info_coords", ["Coordinates", "Koordinātas", "Координаты", "Координати"]),
    ("info_map_q", ["Show this place on the map?", "Rādīt šo vietu kartē?", "Показать это место на карте?", "Показати це місце на мапі?"]),
    ("info_size", ["Size", "Izmērs", "Размер", "Розмір"]),
    ("info_saved", ["Saved", "Saglabāts", "Сохранено", "Збережено"]),
    ("info_delete", ["Will be deleted", "Tiks dzēsts", "Будет удалено", "Буде видалено"]),
    ("info_prompt", ["AI prompt", "AI uzdevums", "Запрос ИИ", "Запит ШІ"]),
    ("info_days", ["after {d} days (not if liked)", "pēc {d} dienām (ja nav atzīmēts ar Patīk)", "через {d} дн. (если не отмечено «Нравится»)", "через {d} дн. (якщо не позначено «Подобається»)"]),
    ("liked_msg", ["Added to Liked — this picture will never be deleted.", "Pievienots Patīk — šis attēls nekad netiks dzēsts.", "Добавлено в «Нравится» — эта картинка никогда не удалится.", "Додано до «Подобається» — це зображення ніколи не видалиться."]),
    ("disliked_msg", ["This picture will not be shown again.", "Šis attēls vairs netiks rādīts.", "Эта картинка больше не будет показываться.", "Це зображення більше не показуватиметься."]),
    ("paused_msg", ["Wallpaper changing is paused.", "Fona maiņa apturēta.", "Смена обоев приостановлена.", "Зміну шпалер призупинено."]),
    ("resumed_msg", ["Wallpaper changing is on again.", "Fona maiņa atkal ieslēgta.", "Смена обоев снова включена.", "Зміну шпалер знову ввімкнено."]),
    // Phase B
    ("w_fog", ["Fog", "Migla", "Туман", "Туман"]),
    ("w_storm", ["Thunderstorm", "Pērkona negaiss", "Гроза", "Гроза"]),
    ("w_nodata", ["No weather data yet", "Vēl nav laikapstākļu datu", "Данных о погоде пока нет", "Даних про погоду ще немає"]),
    ("lbl_ai_key", ["Key", "Atslēga", "Ключ", "Ключ"]),
    ("menu_preview", ["Desktop preview", "Darbvirsmas priekšskatījums", "Предпросмотр рабочего стола", "Попередній перегляд робочого столу"]),
    ("preview_none", ["No wallpaper yet — it is being downloaded…", "Fona attēla vēl nav — notiek lejupielāde…", "Обоев пока нет — идёт загрузка…", "Шпалер ще немає — триває завантаження…"]),
    ("upd_url", ["Update address", "Atjauninājumu adrese", "Адрес обновлений", "Адреса оновлень"]),
    ("upd_not_set", ["The update channel is not set yet.", "Atjauninājumu kanāls vēl nav iestatīts.", "Канал обновлений пока не задан.", "Канал оновлень ще не задано."]),
    ("upd_none", ["You have the newest version.", "Jums ir jaunākā versija.", "У вас самая новая версия.", "У вас найновіша версія."]),
    ("upd_error", ["Error:", "Kļūda:", "Ошибка:", "Помилка:"]),
    ("upd_installing", ["Downloading the update…", "Lejupielādē atjauninājumu…", "Загрузка обновления…", "Завантаження оновлення…"]),
    ("find_none", ["Nothing found. Check the name and the country.", "Nekas nav atrasts. Pārbaudiet nosaukumu un valsti.", "Ничего не найдено. Проверьте название и страну.", "Нічого не знайдено. Перевірте назву та країну."]),
    ("place_now", ["Now:", "Tagad:", "Сейчас:", "Зараз:"]),
    ("dl_failed", ["Could not get a new picture:", "Neizdevās iegūt jaunu attēlu:", "Не удалось получить новую картинку:", "Не вдалося отримати нове зображення:"]),
    ("offline_used", ["No internet — a saved picture is shown.", "Nav interneta — rāda saglabātu attēlu.", "Нет интернета — показана сохранённая картинка.", "Немає інтернету — показано збережене зображення."]),
    ("info_link", ["Link", "Saite", "Ссылка", "Посилання"]),
    ("cat_own", ["My words", "Mani vārdi", "Мои слова", "Мої слова"]),
    ("browse_title", ["Choose a folder", "Izvēlieties mapi", "Выберите папку", "Виберіть теку"]),
    ("loading", ["Loading…", "Ielādē…", "Загрузка…", "Завантаження…"]),
    ("hist_start", ["This is the first picture of the history.", "Šis ir vēstures pirmais attēls.", "Это первая картинка в истории.", "Це перше зображення в історії."]),
    ("like_own", ["This picture is from your own folder — it is never deleted.", "Šis attēls ir no jūsu mapes — tas netiek dzēsts.", "Эта картинка из вашей папки — она не удаляется.", "Це зображення з вашої теки — воно не видаляється."]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_four_texts_and_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for (k, v) in TABLE {
            assert!(seen.insert(*k), "duplicate key {k}");
            for (i, s) in v.iter().enumerate() {
                assert!(!s.trim().is_empty(), "key {k} language {i} empty");
            }
        }
    }

    #[test]
    fn every_used_key_exists() {
        let srcs = [
            include_str!("main.rs"),
            include_str!("settings.rs"),
            include_str!("widgets.rs"),
            include_str!("preview.rs"),
            include_str!("menu.rs"),
            include_str!("calc_widget.rs"),
            include_str!("worker.rs"),
            include_str!("wallpaper.rs"),
        ];
        for src in srcs {
            let mut rest = src;
            while let Some(p) = rest.find("t(\"") {
                let after = &rest[p + 3..];
                let end = after.find('"').unwrap();
                let key = &after[..end];
                // only the function t(), not e.g. request("GET")
                let word = p > 0 && rest[..p].chars().last().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false);
                assert!(word || TABLE.iter().any(|(k, _)| *k == key), "missing text key {key}");
                rest = &after[end..];
            }
        }
    }

    #[test]
    fn lang_codes() {
        assert_eq!(Lang::from_code("LV"), Some(Lang::Lv));
        assert_eq!(Lang::from_langid(0x0419), Lang::Ru);
        assert_eq!(Lang::from_langid(0x0409), Lang::En);
    }
}

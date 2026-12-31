#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.trim().eq_ignore_ascii_case("ru") {
            Self::Ru
        } else {
            Self::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
        }
    }
}

pub struct Strings {
    pub nav_folders: &'static str,
    pub nav_device: &'static str,
    pub nav_activity: &'static str,
    pub nav_general: &'static str,
    pub save: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub paused: &'static str,

    pub folders_title: &'static str,
    pub folders_desc: &'static str,
    pub add_folders: &'static str,
    pub auto_detect: &'static str,
    pub remove_selected: &'static str,
    pub remove: &'static str,
    pub no_folders: &'static str,
    pub no_folders_hint: &'static str,
    pub paste_path_hint: &'static str,
    pub add: &'static str,
    pub watch_subfolders: &'static str,
    pub extensions: &'static str,

    pub device_title: &'static str,
    pub device_desc: &'static str,
    pub ip_address: &'static str,
    pub port: &'static str,
    pub pin_label: &'static str,
    pub label_field: &'static str,
    pub label_hint: &'static str,
    pub scan_network: &'static str,
    pub scanning: &'static str,
    pub test_connection: &'static str,
    pub checking: &'static str,
    pub found_on_network: &'static str,
    pub use_btn: &'static str,

    pub activity_title: &'static str,
    pub nothing_sent: &'static str,
    pub sent_word: &'static str,
    pub failed_word: &'static str,

    pub general_title: &'static str,
    pub language: &'static str,
    pub autostart_label: &'static str,
    pub pause_watching_label: &'static str,
    pub apply_save: &'static str,
    pub config_file: &'static str,
    pub tray_hint: &'static str,
    pub no_device_set: &'static str,
}

pub fn tr(lang: Lang) -> Strings {
    match lang {
        Lang::En => Strings {
            nav_folders: "Folders",
            nav_device: "Device",
            nav_activity: "Activity",
            nav_general: "General",
            save: "Save",
            pause: "Pause",
            resume: "Resume",
            paused: "Paused",

            folders_title: "Watched folders",
            folders_desc: "New clips and screenshots in these folders are sent to your phone automatically.",
            add_folders: "Add folders...",
            auto_detect: "Auto-detect",
            remove_selected: "Remove selected",
            remove: "Remove",
            no_folders: "No folders added yet.",
            no_folders_hint: "Click \"Add folders...\" to select NVIDIA, OBS, ShareX, etc.",
            paste_path_hint: "Paste folder path manually...",
            add: "Add",
            watch_subfolders: "Watch subfolders",
            extensions: "File extensions",

            device_title: "Target phone",
            device_desc: "Open ClipDrop on Android, enable Receiver, and enter the IP and PIN shown there.",
            ip_address: "IP address",
            port: "Port",
            pin_label: "6-digit PIN",
            label_field: "Label",
            label_hint: "Optional name",
            scan_network: "Scan network",
            scanning: "Scanning...",
            test_connection: "Test connection",
            checking: "Checking...",
            found_on_network: "Found on network",
            use_btn: "Use",

            activity_title: "Transfer log",
            nothing_sent: "Nothing sent yet.",
            sent_word: "sent",
            failed_word: "failed",

            general_title: "General",
            language: "Language",
            autostart_label: "Start ClipDrop with Windows (minimized to tray)",
            pause_watching_label: "Pause folder watching",
            apply_save: "Apply & Save",
            config_file: "Config file",
            tray_hint: "Closing this window hides ClipDrop to the system tray. Right-click the tray icon to quit.",
            no_device_set: "No device set",
        },
        Lang::Ru => Strings {
            nav_folders: "Папки",
            nav_device: "Телефон",
            nav_activity: "История",
            nav_general: "Общие",
            save: "Сохранить",
            pause: "Пауза",
            resume: "Продолжить",
            paused: "На паузе",

            folders_title: "Отслеживаемые папки",
            folders_desc: "Новые клипы и скрины из этих папок автоматически улетают на телефон.",
            add_folders: "Выбрать папки...",
            auto_detect: "Автопоиск",
            remove_selected: "Удалить выбранные",
            remove: "Убрать",
            no_folders: "Папки ещё не добавлены.",
            no_folders_hint: "Нажми «Выбрать папки...», чтобы отметить NVIDIA, OBS, ShareX и т.д.",
            paste_path_hint: "Или вставь путь вручную...",
            add: "Добавить",
            watch_subfolders: "Следить за подпапками",
            extensions: "Расширения файлов",

            device_title: "Целевой телефон",
            device_desc: "Открой ClipDrop на Android, включи приём и впиши IP и PIN с экрана.",
            ip_address: "IP-адрес",
            port: "Порт",
            pin_label: "PIN (6 цифр)",
            label_field: "Название",
            label_hint: "Необязательно",
            scan_network: "Поиск в сети",
            scanning: "Ищу...",
            test_connection: "Проверить связь",
            checking: "Проверка...",
            found_on_network: "Найдено в сети",
            use_btn: "Выбрать",

            activity_title: "Журнал отправок",
            nothing_sent: "Пока ничего не отправлено.",
            sent_word: "отправлено",
            failed_word: "ошибок",

            general_title: "Общие настройки",
            language: "Язык интерфейса",
            autostart_label: "Запускать вместе с Windows (свёрнуто в трей)",
            pause_watching_label: "Пауза отслеживания",
            apply_save: "Применить и сохранить",
            config_file: "Файл конфигурации",
            tray_hint: "Крестик сворачивает ClipDrop в трей. Полный выход — через правый клик по иконке в трее.",
            no_device_set: "Телефон не задан",
        },
    }
}

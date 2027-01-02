"""Presentation data for the GTK client. Page names and stored values are stable keys."""

# Material Symbols Rounded and a symbolic fallback for older versions of Pango.
PAGE_ICONS = {
    "Appearance": ("\ue40a", "applications-graphics-symbolic"),
    "Taskbar": ("\uf7e6", "view-list-symbolic"),
    "Desktop & apps": ("\ue5c3", "view-grid-symbolic"),
    "Windows": ("\ue069", "window-new-symbolic"),
    "Keyboard & pointer": ("\ue312", "input-keyboard-symbolic"),
    "Motion": ("\ue71c", "media-playback-start-symbolic"),
    "Notifications & controls": ("\ue7f5", "preferences-system-notifications-symbolic"),
    "Advanced": ("\ue429", "preferences-system-symbolic"),
    "Displays": ("\ue3ab", "display-brightness-symbolic"),
    "Sound": ("\ue050", "audio-volume-high-symbolic"),
    "Network": ("\ue63e", "network-wireless-symbolic"),
    "Bluetooth": ("\ue1a7", "bluetooth-active-symbolic"),
    "Power": ("\ue1a5", "battery-good-symbolic"),
}

RU = {
    "Interface": "Интерфейс", "Custom wallpaper": "Свои обои", "App icons": "Значки приложений",
    "Font directory": "Папка шрифтов", "More settings": "Дополнительные параметры",
    "Hide extra settings": "Скрыть дополнительные параметры", "Dismiss": "Закрыть",
    "Tonal spot": "Пастель", "Vibrant": "Яркая", ("appearance.variant", "Expressive"): "Контраст",
    "Content": "Гармония", "Fidelity": "Точная", "Rainbow": "Радуга",
    "Fruit salad": "Фрукты", "Neutral": "Спокойная", "Monochrome": "Моно",
    "Expand apps to fill the screen": "Разворачивать приложения на весь экран",
    "Dialogs and fixed-size windows stay floating.": "Диалоги и окна фиксированного размера останутся поверх других окон.",
    "Use wallpaper colors on Home and the taskbar. All apps keeps the original colors.": "Цвета обоев на главном экране и панели задач. В списке приложений сохранятся исходные цвета.",
    "Taskbar height": "Высота панели", "App icon size": "Размер значков", "Icon spacing": "Расстояние между значками",
    "Clock and battery text": "Размер текста часов и заряда", "Status icon size": "Размер значков состояния",
    "Status bar height": "Высота строки состояния", "Expanded app drawer": "Расширенный список приложений",
    "Initial window width": "Ширина окна при открытии", "Initial window height": "Высота окна при открытии",
    "Preview columns": "Столбцы миниатюр", "Preview rows": "Строки миниатюр",
    "Minimum screen width for grid": "Минимальная ширина для сетки",
    "Use the carousel on narrower screens.": "На более узких экранах окна листаются по одному.",
    "Minimum app width": "Минимальная ширина приложения", "Divider width": "Ширина разделителя",
    "Divider touch area": "Область нажатия на разделитель", "Pointer size": "Размер указателя",
    "Terminal": "Терминал", "Switch theme": "Сменить тему", "Close window": "Закрыть окно",
    "Default timeout in seconds": "Время показа в секундах", "Expanded shade": "Расширенная шторка",
    "Applies when the app sets no timeout. Use 0 to keep notifications.": "Если приложение не указало время показа. Введите 0, чтобы оставлять уведомления в шторке.",
    "Touchpad": "Тачпад", "Tap to click": "Нажатие касанием", "Tap drag": "Перетаскивание касанием",
    "Drag lock": "Фиксация перетаскивания", "Disable while typing": "Отключать при наборе текста",
    "Kinetic scroll": "Прокрутка по инерции", "Invert scroll": "Обратная прокрутка",
    "Scroll friction": "Замедление прокрутки", "Swipe distance": "Длина жеста",
    "Lift your finger to keep dragging. Tap again to release.": "Можно оторвать палец, продолжая перетаскивание. Коснитесь ещё раз, чтобы отпустить.",
    "Let lists coast after a two-finger scroll.": "Списки продолжают двигаться после прокрутки двумя пальцами.",
    "Drag to reorder": "Перетащите для перемещения", "Move up": "Переместить вверх", "Move down": "Переместить вниз",
    "Settings": "Настройки", "Find a setting": "Поиск настроек", "Search results": "Результаты поиска",
    "No matches": "Ничего не найдено", "Saved": "Сохранено", "Appearance": "Оформление",
    "Taskbar": "Панель задач", "Desktop & apps": "Экран и приложения", "Windows": "Окна",
    "Keyboard & pointer": "Клавиатура и мышь", "Motion": "Анимация",
    "Notifications & controls": "Уведомления и шторка", "Advanced": "Дополнительно",
    "Displays": "Дисплей", "Sound": "Звук", "Network": "Сеть", "Power": "Питание",
    "Colors": "Цвета", "Wallpaper": "Обои", "Fonts": "Шрифты", "Typography": "Типографика",
    "Home": "Главный экран", "Apps": "Приложения", "Launcher": "Список приложений",
    "Navigation": "Навигация", "Statusbar": "Строка состояния", "Dock": "Панель приложений",
    "Window": "Окна", "Overview": "Недавние приложения", "Split": "Разделение экрана",
    "Shortcuts": "Сочетания клавиш", "Cursor": "Указатель", "Input": "Ввод",
    "Calendar": "Календарь", "Notifications": "Уведомления", "Quick Settings": "Быстрые настройки",
    "Shade": "Шторка", "Shape": "Форма", "Shadow": "Тень", "Switch": "Переключатели",
    "Pinned applications": "Закреплённые приложения", "Manage": "Изменить",
    "Find an app": "Поиск приложений",
    "Hardware input": "Устройства ввода",
    "Device options apply on reconnect in a direct session.": "В прямом сеансе изменения вступают в силу после переподключения устройства.",
    "Apply": "Применить", "Open": "Открыть", "Reset": "Сбросить", "Restore default": "Вернуть значение по умолчанию",
    "Press Enter to apply": "Нажмите Enter, чтобы применить", "Choose": "Выбрать", "Cancel": "Отмена",
    "Browse…": "Обзор…", "System navigation": "Системная навигация", "Home wallpaper": "Обои главного экрана",
    "Home clock": "Часы на главном экране", "Home focus timer": "Таймер концентрации",
    "Home media controls": "Управление воспроизведением", "Shell language": "Язык интерфейса",
    "Three buttons": "Три кнопки", "Gesture handle": "Жесты", "Image": "Изображение",
    "Bloom": "Цветение", "Horizon": "Горизонт", "Tonal": "Оттенки", "Analog": "Аналоговые", "Digital": "Цифровые",
    "Auto": "Автоматически", "Desktop layout": "Режим рабочего стола", "Tablet": "Планшет",
    "Classic desktop": "Классический", "Android on PC": "Android на ПК", "Color source": "Источник цветов",
    "System palette": "Системная палитра", "Local palette": "Своя палитра", "Color mode": "Цветовая тема",
    "Local color mode": "Локальная тема", "Local seed color": "Основной цвет", "Local palette variant": "Стиль палитры",
    "Wallpaper file": "Файл обоев", "Image layout": "Масштаб обоев", "Fill": "Заполнить", "Fit": "Вместить", "Center": "По центру",
    "Wallpaper x": "Положение по горизонтали", "Wallpaper y": "Положение по вертикали",
    "Dark": "Тёмная", "Light": "Светлая", "Dark theme": "Тёмная тема", "Light theme": "Светлая тема",
    "Shell typeface": "Шрифт интерфейса", "System icons": "Системные значки", "Text scale": "Размер текста",
    "Rounded": "Скруглённые", "Classic": "Классические", "Directory": "Папка шрифтов",
    "Select Image after choosing a wallpaper file.": "Для своих обоев выберите файл ниже и включите режим «Изображение».",
    "Choose a PNG, JPEG or WebP up to 32 MiB. Select Image above to display it.": "PNG, JPEG или WebP размером до 32 МиБ.",
    "Use the system palette or generate colors from a local seed.": "Используйте системные цвета или создайте свою палитру.",
    "Follow the system or choose a light or dark palette.": "Как в системе, всегда светлая или всегда тёмная.",
    "Used for local colors or when the system palette is unavailable.": "Используется для своей палитры или когда системные цвета недоступны.",
    "Choose how the seed color shapes the local palette.": "Выберите, как основной цвет влияет на оттенки интерфейса.",
    "Enter a hex color such as #6750A4 or leave empty to sample the wallpaper.": "Введите код цвета, например #6750A4. Оставьте поле пустым, чтобы взять цвет с обоев.",
    "A directory with Regular.ttf and optional Medium.ttf and Bold.ttf takes priority over the built-in typeface.": "В этой папке должен быть Regular.ttf. Можно добавить Medium.ttf и Bold.ttf.",
    "Show labels": "Подписи приложений", "Show search": "Строка поиска", "Show clock": "Показывать часы",
    "Show date": "Показывать дату", "Clock and date position": "Часы и дата", "Left": "Слева", "Right": "Справа",
    "Place timer before media": "Таймер перед плеером", "Icon background shape": "Форма значков",
    "Themed icons": "Тематические значки", "Circle": "Круг", "Rounded square": "Скруглённый квадрат",
    "Squircle": "Суперэллипс", "Label size": "Размер подписей", "Max columns": "Столбцы", "Max rows": "Строки",
    "Smart Dock quick settings tiles": "Плитки Smart Dock", "Android quick settings tiles": "Быстрые настройки",
    "Compact switches": "Компактные переключатели", "Columns of full tiles": "Столбцы плиток",
    "Audio output": "Аудиовыход", "Night light": "Ночной свет", "Do not disturb": "Не беспокоить",
    "Battery": "Батарея", "Clock": "Часы", "System tray order": "Значки в строке состояния",
    "Quick settings tiles": "Плитки быстрых настроек", "History limit": "Лимит истории",
    "Show tray": "Значки в строке состояния", "Preset": "Стиль анимации",
    "Enable half-width icons with labels below. Hidden switches keep their size.": "Значки с подписью под ними занимают вдвое меньше места.",
    "Drag the handle or use the arrows. Hidden items appear last.": "Перетащите плитку или нажмите стрелку. Скрытые плитки находятся внизу.",
    "Keep at least one tile visible": "Оставьте хотя бы одну плитку",
    "Reduce motion": "Меньше движения", "Skip transitions and spring effects.": "Отключить переходы и пружинные эффекты.",
    "Motion preset": "Стиль анимации", "Overall speed": "Общая скорость", "Rebound": "Упругость",
    "Windows, Recents and panels": "Окна, недавние приложения и панели", "Press response": "Отклик на нажатие",
    "Visual effects": "Визуальные эффекты", "Preview movement": "Посмотреть анимацию",
    "Press": "Нажатие", "Panel": "Панель", "Effect": "Эффект",
    "Show advanced motion": "Показать дополнительные параметры", "Hide advanced motion": "Скрыть дополнительные параметры",
    "Preview a preset before applying it. Explicit spring settings take priority.": "Сначала посмотрите пример. Настройки упругости вручную имеют приоритет.",
    "Current output": "Текущий режим", "Nested session": "Вложенный сеанс", "Display mode": "Режим дисплея",
    "The host controls resolution and refresh rate. Resize the Materialand window to change its work area.": "Разрешение и частоту обновления задаёт основная система. Чтобы изменить рабочую область, измените размер окна Materialand.",
    "Reverts automatically after 15 seconds": "Через 15 секунд вернётся прежний режим", "Keep mode": "Сохранить",
    "Audio devices": "Аудиоустройства", "Changes affect the host audio session.": "Изменения влияют на звук в основной системе.",
    "Volume": "Громкость", "Output": "Вывод звука", "Profiles and per-app volume": "Профили и громкость приложений",
    "No devices available": "Нет доступных устройств", "Changes affect the host network.": "Настройки сети изменятся и в основной системе.",
    "Connect": "Подключить", "Add or edit a network": "Добавить или изменить сеть",
    "Bluetooth devices": "Устройства Bluetooth", "Changes affect the host Bluetooth adapter.": "Используется адаптер Bluetooth основной системы.",
    "Discover and pair devices": "Поиск и подключение устройств", "Power profile": "Режим питания", "Profile": "Профиль",
    "Applies to this PC.": "Изменяет режим питания этого компьютера.", "Brightness": "Яркость",
}

UI_CSS = """
window, headerbar, popover contents {
    font-family: %(family)s, sans-serif;
    font-size: %(size)spx;
    background: %(background)s;
    color: %(on_surface)s;
}
headerbar { padding: 14px 22px; box-shadow: none; border: none; }
headerbar .app-title { font-size: 1.94em; font-weight: 600; margin-left: 12px; }
headerbar searchentry, headerbar entry {
    background: %(high)s;
    color: %(on_surface)s;
    box-shadow: none;
    border-radius: 32px;
    min-height: 52px;
    padding: 0 20px;
    border: 0;
}
headerbar searchentry:focus-within { outline: 2px solid %(accent)s; }
headerbar searchentry image { color: %(detail)s; margin-right: 8px; }
headerbar windowcontrols button { border-radius: 40px; }
.sidebar { background: transparent; padding: 0 8px 20px 20px; }
.sidebar row {
    background: transparent;
    color: %(on_surface)s;
    transition: background-color 140ms ease-out;
    border-radius: 36px;
    margin: 1px 0;
    padding: 9px 18px 9px 12px;
    font-weight: 500;
}
.sidebar row:hover { background: %(sidebar)s; }
.sidebar row:selected { background: %(selected)s; color: %(on_selected)s; }
.sidebar row:active { background: %(accent_bg)s; border-radius: 18px; }
.nav-icon { min-width: 44px; min-height: 44px; border-radius: 28px; }
.symbol { font-family: "Material Symbols Rounded"; font-weight: 400; font-size: 24px; }
%(badges_css)s
.sidebar row:selected .nav-icon { background: %(on_selected)s; color: %(selected)s; }
.page-title { font-size: 1.94em; font-weight: 600; margin: 0 0 14px 12px; }
.back { border: 0; box-shadow: none; background: %(card)s; color: %(on_surface)s; min-width: 46px; min-height: 46px; border-radius: 40px; }
.back:hover { background: %(selected)s; }
.back + .page-title { margin: 0; }
.app-art { min-width: 48px; min-height: 48px; background: %(accent_bg)s; color: %(on_accent_bg)s; border-radius: 32px; font-size: 1.25em; }
.group-title { font-size: 0.94em; font-weight: 600; color: %(accent)s; margin: 18px 0 10px 20px; }
.setting-row { background: %(card)s; border-radius: 5px; padding: 14px 22px; min-height: 50px; }
.setting-row:first-child { border-top-left-radius: 26px; border-top-right-radius: 26px; }
.setting-row:last-child { border-bottom-left-radius: 26px; border-bottom-right-radius: 26px; }
.setting-row .detail { color: %(detail)s; font-size: 0.87em; }
.setting-row .name { font-weight: 500; }
.switch-row:hover { background: %(high)s; }
.switch-row:active { background: %(selected)s; }
.snackbar {
    background: %(on_surface)s;
    color: %(background)s;
    border-radius: 32px;
    padding: 14px 26px;
    margin-bottom: 22px;
    font-weight: 500;
    box-shadow: 0 3px 12px rgba(0,0,0,0.2);
}
.snackbar button { color: %(background)s; border-radius: 30px; background: transparent; }
.setting-row button, .setting-row entry, .setting-row spinbutton, .more {
    background: %(selected)s;
    color: %(on_selected)s;
    border: 0;
    box-shadow: none;
    text-shadow: none;
    border-radius: 30px;
    min-height: 40px;
    padding: 2px 16px;
    font-size: 0.94em;
    font-weight: 500;
}
.setting-row entry { background: %(high)s; color: %(on_surface)s; font-weight: 400; }
.more { margin-top: 16px; }
.setting-row button:hover, .more:hover { background: %(accent_bg)s; color: %(on_accent_bg)s; }
.setting-row button:active, .more:active { background: %(accent)s; color: %(on_accent)s; border-radius: 16px; }
.setting-row button.reset {
    background: transparent;
    color: %(detail)s;
    padding: 0;
    min-width: 40px;
    opacity: 0.65;
}
.setting-row button.reset:hover, .setting-row button.reset:focus-visible { background: %(high)s; opacity: 1; }
switch { min-width: 52px; min-height: 30px; border: 2px solid %(detail)s; border-radius: 28px; background: %(high)s; color: %(high)s; }
switch image { color: transparent; }
switch slider { min-width: 24px; min-height: 24px; background: %(detail)s; border: none; box-shadow: none; margin: 3px; }
switch:checked { background: %(accent)s; border-color: %(accent)s; color: %(accent)s; }
switch:checked slider { background: %(on_accent)s; }
scale highlight, progressbar progress { background: %(accent)s; border: none; }
scale trough, progressbar trough { background: %(high)s; min-height: 14px; border-radius: 24px; }
"""

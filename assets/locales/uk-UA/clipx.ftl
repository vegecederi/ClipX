# Українська локалізація ClipX (uk-UA)
# Основна українська локаль програми.

## Навігація
nav-section-library = Бібліотека
nav-section-tools = Інструменти
nav-downloads = Завантаження
nav-favorites = Улюблені
nav-history = Історія
nav-video = Відео
nav-audio = Аудіо
nav-playlists = Списки відтворення
nav-other = Інше
nav-terminal = Термінал
nav-converter = Конвертер
nav-compressor = Компресор
nav-settings = Налаштування

## Кнопка «Розділити» та основні дії
action-new-download = Нове завантаження
no-link-title = Посилання не виявлено
no-link-message = У буфері обміну не знайдено коректної URL-адреси медіафайлу. Скопіюйте посилання та спробуйте ще раз.
action-smart-download = Розумне завантаження
action-smart-download-desc = Завантажити з буфера обміну, використовуючи налаштування за замовчуванням
action-custom-download = Індивідуальне завантаження
action-custom-download-desc = Спочатку виберіть формат, якість та місце збереження
action-batch-download = Пакетне завантаження
action-batch-download-soon = Скоро
action-search = Пошук
action-filter = Фільтр
action-clear-search = Очистити пошук
action-paste-url-placeholder = Вставити URL-адресу відео...
action-search-placeholder = Пошук завантажень...
action-download = Завантажити
action-add-to-queue = Додати до черги
action-close = Закрити
action-cancel = Скасувати
action-save = Зберегти
action-ok = OK
action-confirm = Підтвердити
action-browse = Огляд
action-copy = Копіювати
action-copied = Скопійовано
action-reset-default = Скинути до значень за замовчуванням
action-reset = Скинути

## Контекстне меню та дії для елемента завантаження
ctx-open-file = Відкрити файл
ctx-open-folder = Відкрити папку, що містить файл
ctx-copy-url = Скопіювати URL-адресу
ctx-copy-title = Скопіювати назву
ctx-copy-path = Скопіювати шлях до файлу
ctx-open-source = Відкрити сторінку джерела
ctx-rename = Перейменувати
ctx-properties = Властивості
ctx-download-again = Завантажити ще раз
ctx-convert-media = Конвертувати медіафайл
ctx-compress-media = Стиснути медіафайл
ctx-remove-from-history = Видалити з історії
ctx-cancel-all = Скасувати все
ctx-delete-file = Видалити файл
ctx-delete-playlist = Видалити список відтворення
ctx-delete-selected = Видалити вибране
ctx-pause-selected = Призупинити завантаження
ctx-resume-selected = Продовжити завантаження
ctx-retry-selected = Повторити невдалу спробу
ctx-copy-urls = Скопіювати посилання
ctx-pause = Призупинити
ctx-resume = Продовжити
ctx-cancel = Скасувати
ctx-retry = Повторити
ctx-start-now = Почати зараз
ctx-move-up = Перейти вгору
ctx-move-down = Перейти вниз
ctx-view-error = Переглянути деталі помилки
ctx-view-in-terminal = Переглянути в терміналі
ctx-tools = Інструменти

## Стани завантаження
status-ready = Готово
status-downloading = Завантаження триває
status-completed = Завершено
status-processing = Обробка
status-extracting = Витяг метаданих
ctx-remove-queued = Видалити з черги
status-queued = У черзі
ctx-download-priority = Пріоритет завантаження
priority-high = Високий
priority-normal = Нормальний
priority-low = Низький
priority-high-tooltip = Високий пріоритет
priority-low-tooltip = Низький пріоритет
priority-active-note = Пріоритет оновлено. Активні завантаження продовжують працювати без перезапуску.
status-paused = Призупинено
status-failed = Не вдалося
status-cancelled = Скасовано
status-connecting = Підключення
status-merging = Об’єднання
status-converting = Конвертація
progress-eta-left = Залишилося { $time }

## Мітки фільтрів
filter-all-media = Усі медіафайли
filter-all = Усі
filter-active = Активні
filter-queued = У процесі
filter-completed = Завершено
filter-failed = Не вдалося

## Заповнювачі для контекстного пошуку
search-downloads = Пошук завантажень
search-favorites = Пошук в обраному
search-history = Пошук в історії
search-terminal = Пошук у терміналі
placeholder-filename = Введіть ім’я файлу...
placeholder-folder = Виберіть папку...

## Повідомлення у множині та динамічні повідомлення
active-downloads =
    { $count ->
        [one] { $count } активне завантаження
        [few] { $count } активні завантаження
        [many] { $count } активних завантажень
       *[other] { $count } активних завантажень
    }
queued-downloads =
    { $count ->
        [one] { $count } завантаження очікує
        [few] { $count } завантаження очікують
        [many] { $count } завантажень очікують
       *[other] { $count } завантажень очікують
    }
completed-files =
    { $count ->
        [one] { $count } завершений файл
        [few] { $count } завершені файли
        [many] { $count } завершених файлів
       *[other] { $count } завершених файлів
    }
selected-items =
    { $count ->
        [one] { $count } елемент вибрано
        [few] { $count } елементи вибрано
        [many] { $count } елементів вибрано
       *[other] { $count } елементів вибрано
    }
download-completed-msg = Завантаження завершено: { $title }
download-failed-msg = Не вдалося завантажити { $title }.
download-progress-msg = { $progress }% виконано
download-added-msg = Додано до завантажень: { $title }
download-duplicate-msg = Вже є у завантаженнях: { $title }
file-missing-msg = Файл не знайдено на диску: { $path }
no-downloads-found = Завантажень не знайдено

## Порожні стани
empty-downloads-title = Завантажень немає
empty-downloads-desc = Ваші завантаження з’являться тут.
empty-favorites-title = Поки що немає улюблених
empty-favorites-desc = Позначте завершене завантаження зірочкою, щоб зберегти його тут.
empty-history-title = Історія завантажень відсутня
empty-history-desc = Ваша історія завантажень з’явиться тут.
empty-playlists-title = Немає завантажень зі списків відтворення
empty-search-title = Результатів не знайдено
empty-search-desc = Спробуйте інший пошук.
empty-filter-title = Завантажень, що відповідають запиту, немає
empty-terminal-title = Вивід процесу відсутній
empty-terminal-desc = Вивід процесу з’явиться тут.

## Системний трей та сповіщення
tray-toggle = Показати/приховати ClipX
tray-open-downloads = Відкрити папку «Завантаження»
tray-quit = Вийти з ClipX
notif-completed-title = Завантаження завершено
notif-failed-title = Завантаження не вдалося
notif-clipboard-title = Виявлено посилання на медіафайл
notif-clipboard-body = Натисніть «Нове завантаження», щоб розпочати завантаження з буфера обміну.

## Смуга стану
statusbar-dock-left = Прикріпити ліворуч
statusbar-dock-right = Прикріпити праворуч
statusbar-hide = Сховати
statusbar-hide-bar = Сховати панель стану
pref-sb-show = Показати панель стану
statusbar-collapse-sidebar-tooltip = Згорнути бічну панель
statusbar-expand-sidebar-tooltip = Розгорнути бічну панель
statusbar-settings-tooltip = Відкрити налаштування
statusbar-speed-tooltip = Поточна швидкість завантаження
statusbar-status-tooltip = Стан програми

## Спливаюче вікно сповіщень
tip-titlebar-settings = Налаштування
notif-event-completed = Завантаження завершено
notif-event-failed = Завантаження не вдалося
notif-event-warning = Попередження
notif-event-info = Інформація

## Налаштування — Основні розділи
settings-title = Налаштування
settings-section-general = Загальні
settings-section-appearance = Зовнішній вигляд
settings-section-downloads = Завантаження
settings-section-advanced = Додаткові
settings-section-about = Про програму

## Налаштування — Підрозділи
settings-sub-theme = Тема
settings-sub-fonts = Шрифти
settings-sub-metadata = Завантажувати метадані
settings-sub-statusbar = Смуга стану
settings-sub-network = Мережа
settings-sub-behavior = Поведінка завантаження
settings-sub-postprocessing = Пост-обробка
settings-sub-tools = Інструменти та діагностика
settings-sub-tools-general = Загальні
settings-sub-tools-converter = Конвертер
settings-sub-tools-compressor = Компресор
settings-sub-tools-diagnostics = Діагностика
settings-sub-terminal = Термінал

## Налаштування — Загальні
pref-language = Мова
pref-language-info = Змінює мову інтерфейсу. Системні налаштування за замовчуванням відповідають локалі вашої операційної системи.
pref-language-system = Системні налаштування за замовчуванням
pref-notifications = Повідомлення на робочому столі
pref-notifications-info = Відображає системні повідомлення після завершення або невдачі завантаження.
pref-minimize = Згорнути при закритті
pref-minimize-info = Забезпечує роботу ClipX у фоновому режимі після закриття його вікна.
pref-open-double-click = Відкривати файли подвійним клацанням
pref-open-double-click-info = Відкриває готові файли за допомогою системної програми за замовчуванням при подвійному клацанні.
pref-open-enter = Відкривати файли клавішею Enter
pref-open-enter-info = Відкриває вибраний готовий файл при натисканні клавіші Enter.

## Налаштування — Зовнішній вигляд
pref-theme = Тема
pref-theme-system = Системна
pref-theme-default-dark = Темна за замовчуванням
pref-theme-default-light = Світла за замовчуванням
pref-theme-light = Світла
pref-theme-dark = Темна
pref-accent = Колір акценту
pref-accent-info = Змінює основний колір акценту, що використовується в інтерфейсі.
pref-accent-invalid = Введіть дійсний шістнадцятковий код кольору (#RRGGBB).
pref-reduce-motion = Зменшити анімацію
pref-reduce-motion-info = Зменшує необов’язкові анімації інтерфейсу.
pref-primary-font = Основний шрифт
pref-primary-font-info = Використовується для тексту інтерфейсу, кнопок, полів введення, меню, підказок, діалогових вікон та рядка стану.
pref-secondary-font = Додатковий шрифт
pref-ui-font-size = Розмір шрифту інтерфейсу
pref-ui-font-size-info = Базовий розмір тексту інтерфейсу. Заголовки та другорядний текст масштабуються відповідно до нього.
pref-secondary-font-info = Використовується для заголовків груп на бічній панелі, заголовків розділів та заголовків списків. У виведенні терміналу залишається активним монопробільний шрифт.
pref-meta-show = Показати технічні метадані
pref-meta-type-icons = Показати піктограми типів медіа
pref-meta-type-icons-info = Відображати піктограми типів медіа поруч із назвами медіафайлів.
pref-meta-format = Показувати формат файлу
pref-meta-resolution = Показувати роздільну здатність
pref-meta-fps = Показувати частоту кадрів
pref-meta-codecs = Показувати кодеки
pref-meta-bitrate = Показати швидкість передачі даних
pref-meta-size = Показати розмір файлу
pref-meta-duration = Показати тривалість
pref-meta-author = Показати канал або автора
pref-meta-platform = Показати платформу-джерело
pref-meta-date = Показати дату завершення
pref-sb-sidebar = Увімкнути/вимкнути бічну панель
pref-sb-status = Стан програми
pref-sb-speed = Швидкість завантаження
pref-sb-update = Індикатор оновлення
pref-sb-settings = Ярлик налаштувань
pref-sb-reset = Скинути макет панелі стану
pref-sb-reset-desc = Відновити стандартне розташування панелі стану.

## Налаштування — Завантаження
pref-folder = Папка за замовчуванням
pref-folder-info = Каталог призначення, куди зберігаються завершені завантаження.
pref-limit = Максимальна кількість одночасних завантажень
pref-limit-info = Максимальна кількість завантажень, які можуть виконуватися одночасно.
pref-video-format = Бажаний формат відео
pref-audio-format = Бажаний формат аудіо
pref-height = Бажана висота

## Налаштування — Додаткові · Мережа
pref-limit-speed = Обмеження швидкості завантаження
pref-limit-speed-info = Застосовує обмеження швидкості для кожного окремого завантаження за допомогою yt-dlp --limit-rate (не є глобальним мережевим обмеженням).
pref-speed-limit = Обмеження швидкості завантаження
pref-concurrent-fragments = Одночасні фрагменти
pref-concurrent-fragments-info = Кількість фрагментів, що завантажуються паралельно під час кожного завантаження.
pref-timeout = Тайм-аут з’єднання
pref-timeout-info = Тайм-аут з’єднання сокета та читання в секундах.
pref-retries = Кількість спроб завантаження
pref-fragment-retries = Кількість спроб завантаження фрагментів
pref-proxy = Проксі
pref-proxy-info = Опціональна URL-адреса HTTP- або SOCKS-проксі, що передається до yt-dlp. Повноваження ніколи не реєструються.
pref-proxy-placeholder = http://host:port або socks5://host:port

## Налаштування — Додаткові · Поведінка завантаження
pref-resume = Відновити незавершені завантаження
pref-keep-partial = Зберігати частково завантажені файли
pref-restrict-filenames = Обмежити імена файлів
pref-embed-metadata = Вбудувати метадані
pref-embed-thumbnail = Вбудувати мініатюру
pref-embed-subtitles = Вбудовувати субтитри
pref-write-description = Записувати файл опису
pref-write-info-json = Записувати метадані у форматі JSON

## Налаштування — Додаткові · Пост-обробка
pref-keep-original = Зберігати оригінальні файли
pref-audio-quality = Бажана якість звуку
pref-audio-codec = Бажаний аудіокодек
pref-ffmpeg-threads = Потоки FFmpeg
pref-auto = Авто

## Налаштування — Додаткові · Інструменти та діагностика
pref-ytdlp-path = Виконуваний файл yt-dlp
pref-ffmpeg-path = Виконуваний файл FFmpeg
pref-ffprobe-path = Виконуваний файл FFprobe
pref-path-auto = Автоматичне виявлення
pref-check-updates = Перевірити наявність оновлень для yt-dlp
pref-update-ytdlp = Оновити yt-dlp
pref-open-logs = Відкрити папку з журналами
pref-clear-thumbs = Очистити кеш мініатюр
pref-copy-diag = Скопіювати діагностичну інформацію
pref-verbose = Детальний вивід
pref-verbose-info = Увімкнути детальне діагностичне ведення журналу yt-dlp у терміналі та журналах.
tool-not-found = Не знайдено
tool-system-managed = Керується системним менеджером пакетів
tool-checking = Перевірка...
tool-updating = Оновлення...
tool-cache-cleared = Кеш мініатюр очищено.
tool-diag-copied = Діагностична інформація скопійована до буфера обміну.

## Налаштування — Додаткові · Термінал
pref-terminal-autoscroll = Автопрокрутка
pref-terminal-wordwrap = Перенесення слів
pref-terminal-scrollback = Обмеження прокрутки назад
pref-terminal-preserve = Зберігати журнали сеансів
pref-terminal-font-size = Розмір шрифту терміналу

## Сторінка «Термінал»
terminal-title = Термінал
terminal-all-processes = Усі процеси
terminal-search-placeholder = Пошук у виведенні...
terminal-copy-output = Скопіювати виведення
terminal-export-log = Експортувати журнал
terminal-clear = Очистити термінал
terminal-autoscroll = Автопрокрутка
terminal-wordwrap = Перенесення слів
terminal-scroll-bottom = Прокрутити до кінця
terminal-empty = Вивід процесу ще відсутній. Почніть завантаження, щоб переглянути вивід yt-dlp у реальному часі.
terminal-export-notice = Журнал експортовано. Перегляньте файл перед тим, як поділитися ним, щоб переконатися, що в ньому не залишилося конфіденційних даних.
terminal-disabled-title = Термінал вимкнено
terminal-disabled-desc = Увімкніть термінал у налаштуваннях, щоб переглянути вихідні дані процесу yt-dlp у реальному часі.

## Діалогові вікна
dialog-enable-terminal-title = Увімкнути розширений термінал?
dialog-enable-terminal-desc = Термінал надає прямий доступ до виводу процесу yt-dlp та діагностичної інформації. Він призначений для досвідчених користувачів.
dialog-enable-terminal-warn-1 = Вивід процесу може містити URL-адреси, шляхи до локальних файлів та технічну інформацію.
dialog-enable-terminal-warn-2 = Детальний вивід може збільшити використання пам’яті та місця на диску.
dialog-enable-terminal-warn-3 = Експортовані журнали можуть містити приватну інформацію.
dialog-enable-terminal-warn-4 = Вивід у терміналі призначений для усунення несправностей та розширеної діагностики.
dialog-enable-terminal-confirm = Увімкнути термінал

dialog-delete-title = Видалити файл з диска?
dialog-delete-desc = Ви впевнені, що хочете видалити «{ $title }» з диска?
dialog-delete-file-desc = «{ $title }» буде переміщено до системного кошика (або остаточно видалено) та видалено з ClipX.
dialog-delete-confirm = Видалити файл
dialog-delete-playlist-confirm = Видалити список відтворення
dialog-delete-multi-title = Видалити { $count } елементів з диска?
dialog-delete-multi-files-only = Вибрані файли { $files } будуть переміщені до системного кошика (або остаточно видалені) та видалені з ClipX.
dialog-delete-multi-playlists-only = Вибрані списки відтворення ({ $playlists }) та завантажені з них файли буде переміщено до системного кошика (або видалено остаточно) і прибрано з ClipX.
dialog-delete-multi-mixed = Файли ({ $files }) та списки відтворення ({ $playlists }) буде переміщено до системного кошика (або видалено остаточно) і прибрано з ClipX.
dialog-delete-multi-confirm = Видалити все

notice-already-active = Вже завантажується або знаходиться в черзі
notice-terminal-copied = Вивід терміналу скопійовано (конфіденційні дані приховано)
notice-terminal-empty-export = Вивід терміналу для експорту відсутній

dialog-quit-title = Активні завантаження тривають
dialog-quit-desc =
    { $count ->
        [one] Є { $count } активне завантаження. Якщо вийти зараз, його буде скасовано.
        [few] Є { $count } активні завантаження. Якщо вийти зараз, їх буде скасовано.
        [many] Є { $count } активних завантажень. Якщо вийти зараз, їх буде скасовано.
       *[other] Є { $count } активних завантажень. Якщо вийти зараз, їх буде скасовано.
    }
dialog-quit-confirm = Вийти з ClipX

dialog-rename-title = Перейменувати завантаження
dialog-rename-placeholder = Нова назва...
dialog-error-title = Деталі помилки

## Налаштована панель завантажень
custom-title = Налаштований завантажувач
custom-mode-video = Відео
custom-mode-audio = Аудіо
custom-format = Формат
custom-quality = Якість
custom-destination = Місце збереження
custom-loading = Завантаження метаданих медіа...
custom-start = Почати завантаження

## Панель властивостей
props-title = Властивості
props-section-general = Загальні
props-section-media = Медіа
props-section-file = Файл
props-section-dates = Дати
props-field-title = Назва
props-field-url = URL-адреса джерела
props-field-platform = Платформа
props-field-author = Канал / Автор
props-field-path = Шлях до файлу
props-field-format = Формат
props-field-codecs = Кодеки
props-field-resolution = Роздільна здатність
props-field-fps = Частота кадрів
props-field-bitrate = Бітрейт
props-field-duration = Тривалість
props-field-size = Розмір файлу
props-field-status = Статус
props-field-added = Додано
props-field-completed = Завершено
props-field-folder = Папка призначення
props-field-total-videos = Загальна кількість відео
props-field-selected-videos = Вибрані відео
props-field-completed-videos = Завершено
props-field-failed-videos = Не вдалося
props-field-total-size = Сумарний розмір

## Розділ «Про програму»
about-description = ClipX — це сучасний, компактний менеджер завантаження медіафайлів, створений на базі Rust, GPUI та yt-dlp.
about-built-with = Створено з використанням
about-build-info = Інформація про збірку
about-project-credits = Проєкт та автори
about-app-version = Версія програми
about-version-arch = Версія { $version } ({ $arch })
about-build-profile = Профіль збірки
about-target-arch = Цільова архітектура
about-os = Операційна система
about-display-backend = Бекенд відображення
about-git-commit = Коміт Git
about-rustc-version = Компілятор Rust
about-ytdlp-version = Версія yt-dlp
about-ffmpeg-version = Версія FFmpeg
about-ffprobe-version = Версія FFprobe
about-copy-sysinfo = Скопіювати інформацію про систему
about-sysinfo-copied = Інформація про систему скопійована до буфера обміну.
about-third-party = Ліцензії сторонніх розробників
about-license = Ліцензія
about-repository = Репозиторій
about-issues = Система відстеження проблем
about-quit = Вийти з ClipX
about-tech-rust = Мова системи та основне середовище виконання
about-tech-gpui = Фреймворк інтерфейсу користувача для робочого столу з прискоренням на GPU
about-tech-gpui-component = Примітивні компоненти інтерфейсу користувача для GPUI
about-tech-ytdlp = Механізм вилучення та завантаження мультимедіа
about-tech-ffmpeg = Мультиплексування, конвертація та аналіз мультимедіа
about-tech-tokio = Асинхронне середовище виконання для вводу-виводу процесів
about-tech-sqlite = Локальне збереження налаштувань та історії

## v26.2 — Вікно налаштувань, Автоматична повторна спроба, Організація, Контекстне меню та Списки відтворення
settings-search-placeholder = Налаштування пошуку...
settings-no-results = Налаштування, що відповідають вашому пошуку, не знайдено.
settings-cat-general = Загальні
settings-cat-appearance = Зовнішній вигляд
settings-cat-notifications = Повідомлення
settings-section-notifications = Вбудовані повідомлення
pref-notif-enabled = Увімкнути вбудовані повідомлення
pref-notif-enabled-info = Відображати сповіщення операційної системи про завершені та невдалі операції.
pref-notif-downloads = Сповіщення про завантаження
pref-notif-downloads-info = Повідомляти, коли завершиться завантаження медіафайлів або списків відтворення.
pref-notif-conversions = Сповіщення про конвертацію
pref-notif-conversions-info = Повідомляти про завершення конвертації мультимедіа.
pref-notif-compressions = Повідомлення про стиснення
pref-notif-compressions-info = Повідомляти про завершення стиснення медіафайлів.
pref-notif-errors = Повідомлення про помилки
pref-notif-errors-info = Повідомляти про невдале завантаження, конвертацію або стиснення.
pref-notif-when-focused = Повідомляти, коли ClipX знаходиться у фокусі
pref-notif-when-focused-info = Також надсилати вбудовані системні сповіщення, коли головне вікно знаходиться у фокусі.
notif-playlist-completed = Завантаження списку відтворення завершено
notif-batch-conv-completed = Пакетне перетворення завершено
notif-batch-cmp-completed = Пакетне стиснення завершено
settings-cat-downloads = Завантаження
settings-cat-storage = Сховище
settings-sub-storage-disk = Місце на диску
settings-sub-storage-usage = Використання місця в ClipX
settings-cat-network = Мережа
settings-cat-advanced = Додаткові налаштування
settings-cat-terminal = Термінал
settings-cat-tools = Інструменти
settings-cat-about = Про програму

pref-auto-retry = Автоматично повторювати невдалі завантаження
pref-auto-retry-info = Автоматично повторювати спроби у разі тимчасових збоїв мережі з прогресивним відступом (постійні помилки не повторюються).
pref-auto-paste-links = Автоматично вставляти посилання
pref-auto-paste-links-info = Автоматично вставляти посилання на мультимедіа з буфера обміну під час відкриття вікна «Нове завантаження».
pref-max-auto-retries = Максимальна кількість автоматичних повторних спроб
pref-max-auto-retries-info = Максимальна кількість автоматичних спроб повторного завантаження для кожного невдалого завантаження.
pref-organize-by-type = Упорядкувати завантаження за типом
pref-organize-by-type-info = Автоматично зберігати файли у підпапках «Відео», «Аудіо», «Плейлисти» та «Інше» у кореневій папці завантажень.
retry-attempt-status = Повторити спробу { $attempt }/{ $max } · через { $secs } секунд
ctx-cancel-retry = Скасувати повторну спробу

ctx-paste-url = Вставити URL
ctx-select-all = Вибрати все
ctx-pause-all = Призупинити все
ctx-resume-all = Продовжити все
ctx-retry-failed = Повторити невдалі завантаження
ctx-clear-completed = Очистити завершені
ctx-open-downloads-folder = Відкрити папку завантажень

playlist-mode-single = Тільки одне відео
playlist-mode-all = Увесь список відтворення
playlist-mode-select = Вибрати відео
playlist-select-all = Вибрати все
playlist-deselect-all = Скасувати вибір усього
playlist-count =
    { $count ->
        [one] { $count } відео
        [few] { $count } відео
        [many] { $count } відео
       *[other] { $count } відео
    }
settings-open-file = Редагувати у файлі settings.toml
panel-source = Джерело
panel-output = Вихід
panel-subtitles = Субтитри
panel-off = Вимкнути
panel-filename = Ім'я файлу
panel-playlist-hint = Увесь список відтворення · якість за першим елементом

## Діалогове вікно вилучення метаданих
meta-dialog-title = Аналізується медіафайл
meta-stage-platform = Визначення платформи
meta-stage-metadata = Завантаження метаданих
meta-stage-formats = Перевірка доступних форматів
meta-stage-playlist = Аналізується список відтворення
meta-stage-prepare = Готується завантаження
notice-clipboard-empty = Буфер обміну порожній — вставте URL-адресу медіафайлу
notice-clipboard-invalid = Буфер обміну не містить коректної URL-адреси

## Підказки
tip-paste-url = Вставити URL-адресу
tip-dismiss = Закрити
tip-close-search = Закрити пошук
tip-search = Пошук
tip-cancel-lookup = Скасувати пошук
tip-open-file = Відкрити файл
tip-open-destination = Відкрити місце призначення
tip-view-error = Переглянути помилку
tip-resume-retry = Продовжити / повторити
tip-pause-download = Призупинити завантаження
tip-cancel-download = Скасувати завантаження
tip-copy-value = Скопіювати значення
tip-minimize = Згорнути
tip-maximize = Розгорнути
tip-restore = Відновити
tip-close = Закрити
tip-choose-folder = Вибрати папку
tip-choose-executable = Вибрати виконуваний файл
meta-media-fallback = Медіа

## Ідентифікаційні значки медіа
media-badge-audio = { $format } Аудіо
media-badge-audio-generic = Аудіо
media-badge-video = { $format } Відео
media-badge-video-generic = Відео
media-badge-playlist = Список відтворення
media-badge-other = { $format } Файл
media-badge-other-generic = Файл

## Колекція та вибір списку відтворення
playlist-selected-count = { $selected } із { $total } вибраних
playlist-unavailable = Недоступно
playlist-partial-count = { $done }/{ $selected } (всього { $total })

## Контекстні фільтри та сортування
filter-group-type = Тип носія
filter-group-format = Формат файлу
filter-group-state = Штат
filter-group-status = Статус
filter-group-platform = Платформа
filter-group-resolution = Роздільна здатність
filter-group-sort = Сортувати за
filter-all-types = Усі типи
filter-all-formats = Усі формати
filter-all-states = Усі штати
filter-all-downloads = Усі завантаження
filter-all-platforms = Усі платформи
filter-all-resolutions = Усі роздільні здатності
filter-sort-added = Дата додавання
filter-sort-name = Назва
filter-sort-size = Розмір
filter-sort-duration = Тривалість
filter-order-asc = За зростанням
filter-order-desc = За спаданням
filter-reset = Скинути фільтри
filter-group-period = Період
history-period-all = Усі дати
history-period-today = Сьогодні
history-period-yesterday = Вчора
history-period-7d = Останні 7 днів
history-period-30d = Останні 30 днів
history-period-earlier = Раніше

## Перегляд історії
history-group-today = Сьогодні
history-group-yesterday = Вчора
history-group-earlier = Раніше
history-clear-button = Очистити історію
dialog-clear-history-title = Очистити історію завантажень?
dialog-clear-history-desc = Це назавжди видалить усі записи з вашої історії завантажень. Завантажені файли не будуть видалені.
dialog-clear-history-confirm = Очистити історію
tip-clear-search = Очистити пошук

## Зручні повідомлення про помилки завантаження
err-js-runtime-missing = YouTube потребує середовища виконання JavaScript (Deno або Node.js) для розшифрування URL-адрес потоків. Встановіть Deno або перегляньте розділ «Інструменти» у налаштуваннях.
err-http-403-expired = Сервер відхилив URL-адресу медіафайлу (HTTP 403). ClipX оновить метадані та повторить спробу, якщо увімкнено функцію «Автоматична повторна спроба». Детальніше див. у терміналі.

## Уніфікований процес завантаження та виконані дії
pref-new-download-behavior = Новий режим завантаження
pref-new-download-behavior-desc = Оберіть метод завантаження за замовчуванням під час початку нового завантаження.
behavior-ask = Завжди запитувати
behavior-smart = Розумне завантаження
behavior-custom = Індивідуальне завантаження
behavior-batch = Пакетне завантаження
tip-more-options = Більше опцій
tip-play-first = Відтворити перший доступний елемент
tip-playlist-tracks = Треки зі списку відтворення
ctx-delete-files = Видалити файли
dialog-delete-playlist-title = Видалити файли зі списку відтворення з диска?
dialog-delete-playlist-desc = Лише { $count } завантажених файлів, пов’язаних із «{ $title }», буде переміщено до системного кошика (або видалено) та видалено з ClipX.
playlist-no-playable-files = Немає завантажених файлів, доступних для відтворення
playlist-file-missing = Файл більше не існує на диску
panel-choose-mode = Оберіть спосіб завантаження

## Нове вікно майстра завантаження
wizard-step-method = Спосіб
wizard-step-configure = Налаштувати
wizard-step-review = Переглянути
wizard-continue = Продовжити
wizard-back = Назад
wizard-section-playlist = Вміст списку відтворення
wizard-section-format = Формат і якість
wizard-section-file = Файл і місце призначення
wizard-review-type = Тип медіа
wizard-review-output = Формат виводу
wizard-review-quality = Якість
wizard-review-items = Вибрані елементи
wizard-review-folder = Папка призначення
wizard-review-size = Орієнтовний розмір
wizard-media-type-video = Відео
wizard-media-type-audio = Аудіо
wizard-media-type-playlist = Список відтворення
wizard-playlist-total-items = { $count } елементів у списку відтворення
smart-playlist-disabled-desc = Списки відтворення потребують індивідуального налаштування.
playlist-popover-title = Медіафайли у списку відтворення
playlist-items-count =
    { $count ->
        [one] { $count } елемент
        [few] { $count } елементи
        [many] { $count } елементів
       *[other] { $count } елементів
    }
playlist-popover-available =
    { $count ->
        [one] { $count } доступний файл
        [few] { $count } доступні файли
        [many] { $count } доступних файлів
       *[other] { $count } доступних файлів
    }
playlist-popover-search = Пошук медіафайлів у списку відтворення...
playlist-popover-open-folder = Відкрити папку зі списком відтворення
playlist-popover-empty-search = Не знайдено файлів, що відповідають запиту

## Перевірка правильності перейменування та помилки
err-rename-active = Неможливо перейменувати, поки триває завантаження або постобробка.
err-rename-invalid = Неправильна назва. Введіть правильну назву файлу або папки.
err-rename-exists = Файл або папка з цією назвою вже існує.
err-rename-failed = Не вдалося перейменувати на диску: { $reason }

## Конвертер мультимедіа
conv-drop-title = Перетягніть мультимедійні файли сюди
conv-drop-desc = Або натисніть «Відкрити мультимедіа», щоб конвертувати локальні відео та аудіо.
conv-convert-selected = Конвертувати вибране
conv-convert-all = Конвертувати все
conv-queue-title = Додано мультимедіа
conv-output-settings = Налаштування виводу
conv-open-source-folder = Відкрити вихідну папку
conv-copy-name = Скопіювати ім’я файлу
conv-copy-source-path = Скопіювати шлях до джерела
conv-copy-output-path = Скопіювати шлях до конвертованого файлу
conv-cancel = Скасувати
conv-cancel-all = Скасувати все
conv-clear-completed = Очистити завершені
conv-retry = Спробувати ще раз
conv-remove = Видалити
conv-open-file = Відкрити файл
conv-open-folder = Відкрити папку
conv-settings-title = Налаштування конвертації
conv-format = Формат виводу
conv-format-video = Відео
conv-format-audio = Аудіо
conv-format-animated = Анімовані зображення
conv-resolution = Роздільна здатність
conv-fps = Частота кадрів (FPS)
conv-video-codec = Відеокодек
conv-audio-codec = Аудіокодек
conv-video-bitrate = Бітрейт відео
conv-audio-bitrate = Бітрейт аудіо
conv-quality = Якість стиснення
conv-quality-high = Висока (CRF 18)
conv-quality-balanced = Збалансована (CRF 23)
conv-quality-compact = Компактна (CRF 28)
conv-quality-small = Мала (CRF 32)
conv-preserve-metadata = Зберегти метадані
conv-preserve-subtitles = Зберегти субтитри
conv-extract-audio = Витягнути лише аудіо
conv-remux = Ремуксувати без перекодування
conv-remux-desc = Копіює потоки безпосередньо, якщо це сумісно з контейнером
conv-accel-mode = Прискорення
conv-accel-auto = Автоматично
conv-accel-hw = Апаратне прискорення
conv-accel-sw = Програмне кодування
conv-accel-detected = Виявлено: { $backends }
conv-accel-none = Тільки програмне забезпечення (не перевірено наявність апаратного кодера)
conv-output-folder = Папка призначення
conv-browse = Огляд
conv-original = Оригінал
conv-auto = Авто
conv-state-pending = Готово
conv-state-queued = У черзі
conv-state-converting = Перетворюється
conv-state-completed = Завершено
conv-state-failed = Не вдалося
conv-state-cancelled = Скасовано
conv-eta = Очікуваний час завершення { $time }
conv-elapsed = { $time } часу минуло
conv-fallback-sw = Перехід на програмне забезпечення
conv-ffmpeg-unavailable = FFmpeg не знайдено. Встановіть FFmpeg або налаштуйте шлях до нього в налаштуваннях.
conv-notif-completed = Конвертація завершена
conv-notif-failed = Конвертація не вдалася
conv-empty-title = У черзі конвертера немає файлів
conv-empty-desc = Перетягніть локальні мультимедійні файли або скористайтеся пунктом меню «Конвертувати мультимедіа з будь-якого завантаження».
conv-file-picker-title = Виберіть медіафайли для конвертації

## Налаштування — розділ «Інструменти»
settings-tools-converter-enabled = Показати конвертер
settings-tools-converter-enabled-desc = Відобразити вкладку «Конвертер медіа» у розділі «Інструменти» на бічній панелі
settings-tools-compressor-enabled = Показати компресор
settings-tools-compressor-enabled-desc = Відобразити вкладку «Компресор мультимедіа» у розділі «Інструменти» на бічній панелі
settings-tools-terminal-enabled = Показати «Термінал»
settings-tools-terminal-enabled-desc = Відобразити вкладку «Термінал» у розділі «Інструменти» на бічній панелі
settings-tools-output-dir = Папка для конвертованих файлів за замовчуванням
settings-tools-output-dir-desc = Папка призначення для перетворених медіафайлів (за замовчуванням: «Документи/ClipX/Converted»)
settings-tools-cmp-output-dir = Папка для стиснених файлів за замовчуванням
settings-tools-cmp-output-dir-desc = Папка призначення для стиснених медіафайлів (за замовчуванням: «Документи/ClipX/Compressed»)
settings-tools-accel = Режим прискорення за замовчуванням
settings-tools-accel-desc = Спільне для конвертера та компресора: виберіть автоматичне виявлення апаратного забезпечення, примусове використання апаратного забезпечення або завжди використовувати програмне кодування
settings-tools-max-concurrent = Максимальна кількість одночасних завдань
settings-tools-max-concurrent-desc = Спільне обмеження для одночасних завдань конвертації або стиснення за допомогою FFmpeg

## Фільтр джерел терміналу
terminal-source-all = Усі джерела
terminal-source-ytdlp = yt-dlp
terminal-source-ffmpeg = FFmpeg

## Медіакомпресор
cmp-drop-title = Перетягніть медіафайли для стиснення
cmp-drop-desc = Перетягніть відео або аудіо — або натисніть «Відкрити медіа», щоб зменшити розмір файлу.
cmp-queue-title = Медіафайли додано
cmp-queue-count-one = 1 файл готовий
cmp-queue-count-many = { $count } файлів готові
cmp-queue-compressing = Стискання ({ $done }/{ $total })
cmp-overall-progress = { $done }/{ $total } завершено
cmp-clear-completed = Очищення завершено
cmp-compress-selected = Стиснути вибране
cmp-compress-all = Стиснути все
cmp-cancel-all = Скасувати все
cmp-cancel = Скасувати
cmp-retry = Спробувати ще раз
cmp-remove = Видалити
cmp-open-file = Відкрити файл
cmp-open-folder = Відкрити папку
cmp-open-source-folder = Відкрити вихідну папку
cmp-copy-name = Скопіювати ім’я файлу
cmp-copy-source-path = Скопіювати вихідний шлях
cmp-copy-output-path = Скопіювати шлях до стисненого файлу
cmp-apply-compatible = Застосувати до сумісних
cmp-settings-title = Параметри стиснення
cmp-mode = Режим стиснення
cmp-mode-quality = Якість
cmp-mode-balanced = Збалансований
cmp-mode-max = Максимальне стиснення
cmp-mode-custom = Налаштування користувача
cmp-video-codec = Відеокодек
cmp-crf = Якість (CRF)
cmp-video-bitrate = Бітрейт відео
cmp-target-size = Цільовий розмір (МБ)
cmp-target-size-none = Авто
cmp-resolution = Роздільна здатність
cmp-fps = Частота кадрів (FPS)
cmp-preset = Пресет кодування
cmp-keep-aspect = Зберегти пропорції
cmp-accel-mode = Прискорення
cmp-audio-codec = Аудіокодек
cmp-audio-bitrate = Бітрейт аудіо
cmp-audio-vbr = Змінний бітрейт (VBR)
cmp-sample-rate = Частота дискретизації
cmp-channels = Канали
cmp-channels-mono = Моно (1)
cmp-channels-stereo = Стерео (2)
cmp-image-format = Формат виводу
cmp-image-same = Як у оригіналі
cmp-image-quality = Якість зображення
cmp-lossless = Стиснення без втрат
cmp-preserve-transparency = Зберегти прозорість
cmp-alpha-warning = Формат JPEG не підтримує прозорість; прозорі пікселі будуть згладжені.
cmp-preserve-metadata = Зберегти метадані
cmp-original = Оригінал
cmp-auto = Авто
cmp-copy = Копіювати
cmp-output-folder = Папка призначення
cmp-browse = Огляд
cmp-comparison-title = Порівняння розмірів файлів
cmp-original-size = Оригінальний розмір
cmp-estimated-size = Орієнтовний розмір
cmp-estimated-reduction = Орієнтовне зменшення
cmp-final-size = Кінцевий розмір
cmp-actual-reduction = Фактичне зменшення
cmp-estimate-unavailable = Недоступно (змінна швидкість передачі даних / CRF)
cmp-estimate-target = ~{ $size } (цільовий)
cmp-saved = { $size } збережено
cmp-larger = { $size } більший
cmp-pending-final = У процесі обробки
cmp-state-pending = Готово
cmp-state-queued = У черзі
cmp-state-compressing = Стискання
cmp-state-completed = Завершено
cmp-state-failed = Не вдалося
cmp-state-cancelled = Скасовано
cmp-fallback-sw = Перехід на програмне забезпечення
cmp-ffmpeg-unavailable = FFmpeg не знайдено. Встановіть FFmpeg або налаштуйте шлях до нього в налаштуваннях.
cmp-notif-completed = Стиснення завершено
cmp-notif-failed = Стиснення не вдалося
cmp-empty-title = У черзі на стиснення немає файлів
cmp-file-picker-title = Виберіть медіафайли для стиснення
cmp-elapsed = { $time } минуло
cmp-eta = Очікуваний час завершення { $time }

state-deleted = Видалено
tip-deleted-file = Цього файлу більше немає на диску.
state-unavailable = Недоступно
ctx-remove-from-list = Видалити зі списку
ctx-add-favorite = Додати до обраного
ctx-remove-favorite = Видалити з обраного
tip-favorited = Додано до обраного
ctx-copy-original-url = Скопіювати оригінальну URL-адресу

# Автоматичне оновлення
settings-section-updates = Оновлення
pref-auto-check-updates = Автоматично перевіряти наявність оновлень
pref-auto-check-updates-info = Перевіряти наявність нових версій ClipX у фоновому режимі.
pref-auto-download-updates = Автоматично завантажувати оновлення
pref-auto-download-updates-info = Завантажувати доступні оновлення у фоновому режимі без повідомлень.
pref-auto-install-updates = Автоматично встановлювати оновлення
pref-auto-install-updates-info = Застосовувати підготовлені оновлення після закриття ClipX.
pref-release-channel = Канал випуску
pref-release-channel-stable = Стабільний
pref-check-app-updates = Перевіряти наявність оновлень
pref-check-updates-info = Запитати офіційні випуски ClipX зараз.
pref-check-updates-btn = Перевірити зараз
pref-check-updates-download-btn = Завантажити оновлення
pref-check-updates-restart-btn = Перезапустити для оновлення
pref-check-updates-checking = Перевіряється…
pref-check-updates-up-to-date = ClipX оновлено до останньої версії.
pref-current-version = Поточна версія
pref-last-checked = Останнє перевірка
pref-last-checked-never = Ніколи

statusbar-update-checking = Перевірка наявності оновлень…
statusbar-update-downloading = Завантаження оновлення…
statusbar-update-downloading-pct = Завантаження оновлення · { $pct }%
statusbar-update-verifying = Перевірка оновлення…
statusbar-update-ready = Перезапуск для оновлення
statusbar-update-installing = Встановлення оновлення...
statusbar-update-available = Доступне оновлення · { $version }
statusbar-update-failed = Оновлення не вдалося
statusbar-update-ready-tooltip = Перезапустіть ClipX, щоб застосувати { $version }
statusbar-update-blocked = Завершіть активні операції { $count } перед перезапуском для оновлення.
update-inline-downloading = Завантаження { $version } · { $progress } ({ $speed })
update-inline-verifying = Перевірка цілісності та походження { $version }…
update-inline-ready = { $version } перевірено та готово. Буде застосовано після закриття ClipX.
update-inline-ready-manual = { $version } перевірено та готово. Перезапустіть ClipX, щоб застосувати його.
update-inline-available = Доступна версія { $version } ({ $size }).
update-inline-bg-check-off = Автоматична перевірка вимкнена. Ви все одно можете перевірити вручну.

update-dialog-title = Доступне оновлення
update-dialog-current = Поточна версія
update-dialog-new = Нова версія
update-dialog-size = Розмір завантаження
update-dialog-size-unknown = Невідомо
update-dialog-view-notes = Переглянути примітки до випуску
update-dialog-later = Пізніше
update-dialog-download-install = Завантажити та встановити
update-dialog-install-now = Встановити та перезапустити
update-dialog-defer = Встановити пізніше
update-dialog-retry = Спробувати ще раз
update-dialog-close = Закрити
update-dialog-cancel = Скасувати
update-dialog-open-release = Відкрити сторінку випуску
update-dialog-downloading = Завантаження оновлення…
update-dialog-verifying = Перевірка цілісності та походження…
update-dialog-ready = Оновлення перевірено та готове до встановлення.
update-dialog-installing = Запуск оновлення…
update-dialog-cancelled = Завантаження оновлення скасовано.
update-dialog-failed = Оновлення не вдалося
update-dialog-rate-limit = Досягнуто обмеження частоти запитів до API GitHub. Спробуйте ще раз пізніше.
update-dialog-dev-build = Автоматична інсталяція недоступна у розробницьких збірках. Відкрийте офіційну сторінку випуску, щоб завантажити оновлення вручну.
update-dialog-not-writable = Каталог AppImage не доступний для запису. Відкрийте офіційну сторінку випуску, щоб завантажити оновлення вручну.
update-dialog-active-ops-title = Тривають активні операції
update-dialog-active-ops-desc = Наразі виконуються { $count } операції. Завершіть їх перед перезапуском, щоб уникнути переривань.
update-notif-available-title = Доступне оновлення ClipX
update-notif-available-body = Версія { $version } готова до завантаження.
update-notif-ready-title = Оновлення ClipX готове
update-notif-ready-body = Версія { $version } перевірена та готова до встановлення.

# Пакетне завантаження
batch-title = Пакетне завантаження
batch-step-links = Посилання
batch-step-configure = Налаштувати
batch-step-review = Переглянути
batch-links-label = URL-адреси медіафайлів (по одній у рядку)
batch-links-placeholder = Вставте одну або кілька URL-адрес, по одній у рядку…
batch-btn-paste = Вставити
batch-btn-clear = Очистити
batch-count-valid = Коректні: { $count }
batch-count-invalid = Некоректні: { $count }
batch-count-duplicate = { $count ->
    [one] { $count } дублікат
    [few] { $count } дублікати
    [many] { $count } дублікатів
   *[other] { $count } дубліката
}
batch-count-truncated = { $count } пропущено (обмеження { $max })
batch-btn-continue = Продовжити
batch-btn-download-all = Завантажити все
batch-inspecting-progress = Завантаження метаданих ({ $done } / { $total })…
batch-inspect-done = Метадані готові ({ $ready } / { $total })
batch-mode-global = Загальні налаштування
batch-mode-individual = Індивідуальні налаштування
batch-section-media-list = Медіафайли
batch-item-loading = Завантаження метаданих…
batch-item-ready = Готово
batch-item-failed = Помилка
batch-item-retry = Повторити
batch-item-remove = Видалити
batch-item-customized = Налаштування користувача
batch-item-reset = Скинути до загальних налаштувань
batch-item-playlist-dup = Вже у пакеті
batch-item-playlist-select = Вибрати елементи
batch-item-playlist-all = Весь список відтворення
batch-field-type = Тип медіа
batch-field-format = Формат виводу
batch-field-quality = Якість
batch-field-fps = Частота кадрів
batch-field-audio-quality = Якість звуку
batch-field-subtitles = Субтитри
batch-field-priority = Пріоритет
batch-type-video = Відео
batch-type-audio = Аудіо
batch-fps-auto = Авто
batch-quality-best = Найкраще з доступних
batch-review-items = Вибрані медіафайли
batch-review-playlists = Плейлисти
batch-review-errors = Недоступно / помилка
batch-review-destination = Місце призначення
batch-review-priority = Пріоритет
batch-review-estimated-size = Орієнтовний розмір
batch-review-approx = ~{ $size } (приблизно)
batch-review-unknown = Невідомо
batch-review-mode-mixed = Глобальні + { $count } користувацькі
batch-review-mode-global = Глобальні налаштування
batch-review-skipped-hint = Елементи, завантаження яких не вдалося або які порожні, будуть пропущені.
batch-added-msg = { $count } завантаження додано до папки «Завантаження».
notif-batch-summary-title = Пакетне завантаження завершено
notif-batch-summary-body = { $completed } завершено · { $failed } не вдалося · { $cancelled } скасовано

# Тимчасовий попередній перегляд Auto Updater (лише для відладочних збірок)
pref-preview-update-dialog = Діалогове вікно попереднього перегляду оновлення
pref-preview-update-dialog-info = Тільки попередній перегляд для розробників: відкриває справжнє діалогове вікно оновлення з імітованими даними (без мережевих викликів).
update-preview-badge = Режим попереднього перегляду (імітовані дані — без мережі та інсталяції)

# Уніфіковане вікно завантаження
dl-mode-smart = Розумне
dl-mode-custom = Налаштування
dl-mode-batch = Пакетне завантаження
dl-url-placeholder = Вставте URL-адресу медіафайлу...
dl-url-invalid = Введіть коректну URL-адресу HTTP або HTTPS.
dl-url-duplicate = Ця URL-адреса вже додана до черги або завантажується.
dl-mode-smart-desc = Використовує ваші налаштування завантаження за замовчуванням для отримання метаданих та негайного початку завантаження.
dl-mode-custom-desc = Спочатку отримати метадані, а потім вибрати формат, якість, субтитри, ім’я файлу та місце збереження.
dl-mode-batch-desc = Вставте по одному URL-адресу в кожному рядку, щоб одночасно отримати метадані та налаштувати завантаження разом або окремо.
dl-batch-preserved = { $count } URL-адреси збережено в пакетному режимі
dl-clipboard-unavailable = У буфері обміну не знайдено коректної URL-адреси HTTP або HTTPS.
dl-smart-playlist-fallback = Для списків відтворення недоступне розумне завантаження — вибрано режим «Індивідуальне завантаження».
dl-btn-clear = Очистити
dl-btn-paste = Вставити
dl-quick-smart-tip = Швидке інтелектуальне завантаження з буфера обміну
dl-new-download-tip = Нове завантаження
dl-loading-title = Підготовка до завантаження
dl-loading-desc-smart = Аналізується посилання, щоб ClipX міг вибрати найкращий варіант відповідно до ваших налаштувань за замовчуванням.
dl-loading-desc-custom = Аналіз посилання, щоб ви могли вибрати формат, якість, субтитри та місце збереження.
dl-loading-desc-batch = Завантаження метаданих для кожного посилання перед налаштуванням пакетного завантаження.
dl-loading-footer-active = Завантаження детальної інформації про медіафайл…
dl-loading-footer-failed = Не вдалося підготувати це завантаження.
dl-loading-retry = Спробувати ще раз

# Розумні профілі завантаження та управління
settings-sub-downloads-general = Загальні
settings-sub-smart-download = Розумне завантаження
profile-section-profiles = Профілі завантаження
profile-section-media = Налаштування медіафайлів
profile-section-metadata = Метадані та постобробка
profile-section-file = Файл та місце призначення
profile-section-behavior = Поведінка завантаження
profile-active = Активний профіль
profile-active-desc = Профіль за замовчуванням, який використовується функцією «Розумне завантаження» у ClipX.
profile-manage = Керування профілями
profile-manage-desc = Створення, редагування, дублювання, перейменування або скидання профілів завантаження.
profile-window-title = Профілі завантаження
profile-new = Новий профіль
profile-set-active = Встановити як активний
profile-rename = Перейменувати
profile-duplicate = Дублювати
profile-reset-defaults = Скинути до значень за замовчуванням
profile-delete = Видалити
profile-builtin-badge = Вбудований
profile-restore-all = Відновити налаштування за замовчуванням
profile-media-type = Тип медіа
profile-media-video = Відео
profile-media-audio = Аудіо
profile-output-format = Формат виводу
profile-format-auto = Автоматично
profile-max-resolution = Максимальна роздільна здатність
profile-resolution-original = Оригінал
profile-fps = Частота кадрів
profile-fps-original = Оригінал
profile-video-codec = Відеокодек
profile-audio-codec = Аудіокодек
profile-audio-bitrate = Бітрейт аудіо
profile-bitrate-best = Найкраще з доступних
profile-audio-quality = Якість аудіо
profile-embed-metadata = Вбудувати метадані
profile-embed-thumbnail = Вбудувати мініатюру
profile-embed-chapters = Вбудувати розділи
profile-download-subs = Завантажити субтитри
profile-embed-subs = Вбудувати субтитри
profile-sub-lang = Мова субтитрів
profile-use-default-folder = Використовувати папку завантажень за замовчуванням
profile-custom-folder = Папка профілю
profile-organize-by-type = Упорядковувати завантаження за типом
profile-filename-template = Шаблон імені файлу
profile-filename-template-desc = Підтримує { $vars }.
profile-duplicate-behavior = Дублікати файлів
profile-dup-skip = Пропустити існуючі
profile-dup-keep = Зберегти обидва
profile-dup-replace = Замінити існуючі
profile-priority = Пріоритет завантаження
profile-quality-fallback = Коли запитувана якість недоступна
profile-fallback-best = Найкраща доступна якість у межах профілю
profile-fallback-ask = Запитати перед завантаженням
profile-fallback-cancel = Скасувати завантаження
profile-playlist-behavior = Під час отримання списку відтворення
profile-playlist-custom = Відкрити у «Налаштованому завантаженні»
profile-playlist-all = Завантажити весь список відтворення
profile-playlist-cancel = Скасувати завантаження
profile-lossless-note = Формати FLAC та високі бітрейти зберігають або перекодують наявне джерело і не можуть покращити якість оригінального джерела.
profile-summary-format = Формат
profile-summary-quality = Якість
profile-summary-audio = Аудіо
profile-summary-bitrate = Бітрейт
profile-summary-metadata = Метадані
profile-summary-meta-on = Вбудовані
profile-summary-meta-off = Немає
dl-profile-section = Завантажити профіль
dl-profile-smart-note = Завантажити автоматично, використовуючи вибраний профіль.
update-dialog-subtitle = ClipX { $version }
update-dialog-ready-desc = Нова версія ClipX готова до встановлення.
update-preview-pill = Режим попереднього перегляду · імітовані дані
storage-available = доступно
storage-used = Використано
storage-free = Вільний
storage-total = Загалом
storage-open-folder = Відкрити папку
storage-refresh = Оновити
storage-refreshing = Перевірка сховища…
storage-badge-global = Глобальні налаштування за замовчуванням
storage-used-by = Використовується: { $profiles }
storage-volume-disconnected = Том від’єднано або недоступний
storage-volume-unavailable = Не вдалося отримати інформацію про сховище
storage-read-only = Тільки для читання
storage-usage-videos = Відео
storage-usage-audio = Аудіо
storage-usage-playlists = Плейлисти
storage-usage-other = Інше
storage-usage-cache = Кеш
storage-usage-temp = Тимчасові файли
storage-usage-total = Загальне використання місця на диску
storage-usage-note = Враховує лише файли, що відстежуються ClipX, за винятком особистих файлів у спільних папках.
storage-low-space-warn = Недостатньо місця на диску
storage-critical-space-warn = Критично мало місця на диску
profile-save-to = Зберегти в
profile-save-default = Папка завантаження за замовчуванням
profile-save-custom = Власна папка
profile-organize-inherit = Успадкувати глобальні налаштування
profile-organize-enabled = Увімкнено
profile-organize-disabled = Вимкнено
profile-dest-empty = Обрати власну папку
profile-dest-disconnected = Том від’єднано або недоступний
profile-dest-not-writable = Папка не доступна для запису
profile-dest-invalid = Неправильний шлях до папки
dl-dest-error-empty-custom = Для цього профілю потрібно вказати коректну власну папку. Змініть її в розділі «Профілі» або «Налаштування» перед завантаженням.
dl-dest-error-unavailable = Папка призначення недоступна або не доступна для запису: { $path }
dl-smart-destination = Призначення

# Призначення для кожної операції (Нове завантаження: Розумне, Налаштоване, Пакетне)
dest-mode-profile = Профіль за замовчуванням
dest-mode-custom = Власна папка
tip-dest-restore = Відновити значення за замовчуванням профілю

# Перевірка локальних медіафайлів
media-input-rejected-image = «{ $file }» — це зображення. ClipX підтримує лише відео- та аудіофайли.
media-input-rejected-unsupported = «{ $file }» не є підтримуваним форматом відео чи аудіо.
media-input-rejected-many = { $count ->
    [one] { $count } файл було пропущено
    [few] { $count } файли було пропущено
    [many] { $count } файлів було пропущено
   *[other] { $count } файлу було пропущено
} — ClipX підтримує лише відео- та аудіофайли.
media-picker-filter = Відео та аудіо

settings-sub-layout = Макет
pref-navigation-layout = Макет навігації
pref-navigation-layout-info = Бічна панель ліворуч або панель інструментів під рядком заголовка.
layout-vertical = Вертикальний
layout-horizontal = Горизонтальне
pref-show-menu-bar = Показати панель меню
pref-show-menu-bar-info = Меню «Файл», «Редагування», «Вигляд», «Інструменти» та «Довідка» у заголовку вікна. Клавіша F10 відкриває їх.
menu-file = Файл
menu-edit = Редагування
menu-view = «Вигляд»
menu-tools = «Інструменти»
menu-help = «Довідка»
menu-open = «Меню»
menu-exit = «Вихід»
menu-rename = «Перейменувати»
menu-copy-url = Копіювати URL-адресу
menu-select-all = Виділити все
menu-remove = Видалити
menu-properties = Властивості
menu-find = Знайти
menu-preferences = Налаштування…
menu-show-sidebar = Розгорнута бічна панель
menu-show-status-bar = Смуга стану
menu-font-larger = Збільшити розмір шрифту
menu-font-smaller = Зменшити розмір шрифту
menu-font-reset = Скинути розмір шрифту
menu-website = Веб-сайт
menu-report-issue = Повідомити про проблему
menu-check-updates = Перевірити наявність оновлень
menu-about = Про ClipX
menu-diagnostics = Діагностика
update-dialog-title-check = Оновлення програмного забезпечення
update-dialog-check-failed = Не вдалося перевірити наявність оновлень. Перевірте з’єднання.
tool-section-format = Формат
tool-section-video = Відео
tool-section-audio = Аудіо
tool-section-image = Зображення
tool-section-compression = Стиснення
tool-section-estimate = Оцінка розміру
tool-advanced = Розширені налаштування
tool-settings = Налаштування
tool-drop-compact = Перетягніть сюди ще файли
tool-files-count = { $count ->
    [one] { $count } файл
    [few] { $count } файли
    [many] { $count } файлів
   *[other] { $count } файлу
}
tool-status-running = { $count } у процесі
tool-status-done = { $count } завершено
tool-status-failed = { $count ->
    [one] { $count } помилка
    [few] { $count } помилки
    [many] { $count } помилок
   *[other] { $count } помилки
}
action-select-profile = Вибрати профіль

## Обрізувач
nav-trimmer = Обрізувач
ctx-trim-media = Обрізати медіафайл
settings-tools-trimmer-enabled = Обрізувач
settings-tools-trimmer-enabled-desc = Показати інструмент обрізки відео та аудіо.
media-open = Відкрити медіафайл
trim-close = Закрити медіафайл
trim-no-media = Медіафайли не відкрито
trim-empty-title = Відкрити відео- або аудіофайл
trim-empty-hint = Виберіть його за допомогою функції «Відкрити медіафайл», перетягніть сюди або скористайтеся функцією «Обрізати медіафайл» для завантаженого файлу.
trim-loading = Зчитування медіа…
trim-analyzing = Аналіз аудіо…
trim-open-failed = Цей файл не вдалося відкрити
trim-audio-unavailable = Аудіовихід недоступний: попередній перегляд без звуку. Експортовані файли зберігають аудіо.
trim-play = Відтворити (Пробіл)
trim-pause = Пауза (Пробіл)
trim-back = Назад на 5 секунд
trim-forward = Вперед на 5 секунд
trim-prev-frame = Попередній кадр (←)
trim-next-frame = Наступний кадр (→)
trim-set-start = Встановити початок у позиції курсору відтворення (I)
trim-set-end = Встановити кінець у позиції курсору відтворення (O)
trim-play-selection = Відтворити виділене (P)
trim-mute = Вимкнути звук (M)
trim-zoom-in = Збільшити масштаб (+, Ctrl+прокрутка)
trim-zoom-out = Зменшити масштаб (−)
trim-fit = Припасувати до часової шкали (0)
trim-start = Початок
trim-end = Кінець
trim-duration = Тривалість
trim-reset = Вибрати все (R)
trim-accurate = Точне обрізання
trim-lossless = Обрізання без втрат
trim-accurate-note = Точні точки обрізання. Медіафайл перекодується із збереженням вихідних кодеків, якщо доступний кодер.
trim-lossless-note = Без перекодування. Початок прив’язується до попереднього ключового кадру, і в деяких форматах може відбутися незначне обрізання.
trim-keyframe-note = Без перекодування. Вихідний файл почнеться за { $time }, { $delta } секунд до вашої позначки.
trim-name-placeholder = Ім’я файлу (опціонально)
trim-export = Експорт
trim-notif-done = Обрізка завершена
trim-notif-failed = Обрізка не вдалася
media-from-computer = З комп’ютера…
media-from-library = З бібліотеки
media-library-empty = Медіафайлів не завантажено
trim-export-settings = Налаштування експорту
trim-method = Метод обрізки
trim-file-name = Ім’я вихідного файлу
trim-destination = Папка призначення

# API
settings-cat-api = API
pref-api-enabled = Увімкнути сервер API
pref-api-enabled-info = Дає змогу програмам на цьому комп’ютері взаємодіяти з ClipX через HTTP. Сервер недоступний з мережі.
pref-api-port = Порт
pref-api-port-info = Число від 1024 до 65535. Застосовується після натискання Enter або виходу з поля.
pref-api-status = Стан
api-status-disabled = Вимкнено
api-status-starting = Запуск…
api-status-running = Працює
api-status-port-in-use = Не працює: порт { $port } уже зайнятий
api-status-failed = Не працює: { $error }
pref-api-token = Токен доступу
pref-api-token-info = Надсилайте його як Bearer-токен. Створення нового від’єднає програми, що використовують старий.
api-token-copy = Копіювати
api-token-regenerate = Створити новий
api-token-copied = Токен скопійовано
api-token-regenerated = Використовується новий токен
api-token-error = Не вдалося отримати доступ до токена: { $error }
pref-api-folders = Дозволені папки
pref-api-folders-info = API може конвертувати, стискати та обрізати файли з цих папок, а також із папок завантажень і результатів ClipX.
api-section-server = Сервер
api-section-access = Доступ
api-section-media = Медіа
api-folders-empty = Папки не додано
api-folders-add = Додати папку
api-folders-remove = Вилучити
api-folders-refused = Не можна дозволити цілий диск; виберіть папку
pref-api-swagger = Документація API
pref-api-swagger-info = Відкриває Swagger UI у браузері, поки сервер працює.
api-swagger-open = Відкрити Swagger UI
api-trims-title = Обрізання через API
api-trim-queued = У черзі
api-trim-running = Обрізання
api-trim-completed = Завершено
api-trim-failed = Помилка
api-trim-cancelled = Скасовано
api-trim-cancel = Скасувати
api-trim-dismiss = Прибрати

# Clippy
assistant-toggle = Clippy
assistant-new = Нова розмова
assistant-history = Історія
assistant-settings = Налаштування чату
assistant-close = Закрити
assistant-chat = Розмова
assistant-greeting = Привіт! Чим допомогти?
assistant-intro = Запитайте про свої завантаження та медіа або почніть із підказки.
assistant-suggest-download = Завантажити відео за посиланням
assistant-suggest-convert = Конвертувати файл у MP4
assistant-suggest-recent = Що я нещодавно завантажував?
assistant-suggest-organize = Як упорядкувати завантаження?
assistant-placeholder = Запитайте Clippy…
assistant-attach-remove = Прибрати вкладення
assistant-send =  Надіслати
assistant-thinking = Думаю
assistant-setting-model = Модель
assistant-setting-provider = Постачальник
assistant-setting-none = Ще не підключено
settings-cat-clippy = Clippy
clippy-section-assistant = Помічник
clippy-section-provider = Постачальник
clippy-section-replies = Відповіді
pref-clippy-enabled = Увімкнути Clippy
pref-clippy-enabled-info = Показує кнопку та панель помічника
pref-clippy-confirm = Підтверджувати дії
pref-clippy-confirm-info = Запитувати перед операцією, що змінює дані чи файли
pref-clippy-provider = Постачальник
pref-clippy-provider-info = Служба, яка відповідає
pref-clippy-base-url = Базова URL-адреса
pref-clippy-base-url-info = Адреса сервера
pref-clippy-api-key = Ключ API
pref-clippy-api-key-info = Зберігається в системному сховищі облікових даних, а не у файлі налаштувань
pref-clippy-model = Модель
pref-clippy-model-info = Введіть ідентифікатор або виберіть зі списку
pref-clippy-test = Перевірити з’єднання
pref-clippy-test-info = Перевіряє адресу, ключ і модель без генерування
pref-clippy-temperature = Температура
pref-clippy-temperature-info = Вище значення — більше творчості. Порожнє — типове значення постачальника
pref-clippy-max-tokens = Максимум вихідних токенів
pref-clippy-max-tokens-info = Обмеження кожної відповіді. Порожнє — типове значення постачальника
pref-clippy-instructions = Системні інструкції
pref-clippy-instructions-info = Додаткові вказівки для кожної розмови
clippy-provider-choose = Вибрати…
clippy-url-required = Вкажіть адресу сервера, наприклад http://localhost:1234/v1
clippy-url-used = Запити надсилаються на { $url }
clippy-key-checking = Перевірка…
clippy-key-stored = Збережено
clippy-key-save = Зберегти
clippy-key-cancel = Скасувати
clippy-key-show = Показати
clippy-key-hide = Сховати
clippy-key-replace = Замінити
clippy-key-remove = Видалити
clippy-model-refresh = Оновити список
clippy-model-loading = Завантаження моделей…
clippy-model-none = Постачальник не повернув моделей. Введіть ідентифікатор вище.
clippy-model-no-match = Немає відповідних моделей
clippy-test-button = Перевірити
clippy-test-running = Перевірка…
clippy-test-ok = З’єднано. Модель доступна.
clippy-error-store = Системне сховище облікових даних недоступне або заблоковане
clippy-error-store-failed = Системне сховище облікових даних відхилило операцію
clippy-error-missing-key = Спочатку збережіть ключ API
clippy-error-invalid-key = Ключ API містить неприпустимі символи
clippy-error-invalid-url = Базова URL-адреса недійсна
clippy-error-insecure-url = Ключ надсилається лише через HTTPS або на цей комп’ютер
clippy-error-invalid-model = Введіть дійсний ідентифікатор моделі
clippy-error-unreachable = Не вдалося зв’язатися із сервером
clippy-error-timeout = Сервер не відповів вчасно
clippy-error-unauthorized = Ключ API не прийнято
clippy-error-forbidden = Для цього ключа доступ заборонено
clippy-error-model = Ця модель недоступна
clippy-error-not-found = За цією адресою API не знайдено
clippy-error-rate-limit = Досягнуто ліміт запитів. Спробуйте пізніше.
clippy-error-rate-limit-wait = Досягнуто ліміт запитів. Спробуйте через { $seconds } с.
clippy-error-status = Сервер повернув помилку { $status }
clippy-error-response = Відповідь сервера не розпізнано
assistant-setup-title = Налаштуйте Clippy
assistant-setup-body = Виберіть постачальника й модель, щоб почати.
assistant-open-settings = Відкрити налаштування
assistant-model-none = Без моделі
assistant-model-manage = Керувати в налаштуваннях…
assistant-attach = Прикріпити відео чи аудіо
assistant-stop = Зупинити
assistant-stopping = Зупинка…
assistant-retry = Повторити
assistant-jump = Перейти до останнього
assistant-history-delete = Видалити розмову
assistant-history-search = Пошук розмов
assistant-history-today = Сьогодні
assistant-history-yesterday = Учора
assistant-history-week = Останні 7 днів
assistant-history-older = Давніші
assistant-history-empty = Розмов ще немає
assistant-history-empty-hint = Тут зберігатиметься все, про що ви запитаєте Clippy.
assistant-history-no-match = Нічого не знайдено
assistant-history-no-match-hint = Спробуйте інші слова.
assistant-delete-title = Видалити розмову?
assistant-delete-body = «{ $title }» буде видалено назавжди.
assistant-delete-confirm = Видалити
assistant-group-model = Активна модель
assistant-group-conversation = Ця розмова
assistant-group-context = Використання контексту
assistant-style = Стиль відповідей
assistant-style-concise = Стислий
assistant-style-balanced = Збалансований
assistant-style-detailed = Докладний
assistant-language = Мова відповідей
assistant-language-auto = Автоматично
assistant-temporary = Тимчасовий чат
assistant-temporary-hint = Не зберігається в історії.
assistant-temporary-started = Обирається до першого повідомлення.
assistant-tools = Дозволити інструменти
assistant-tools-hint = Дає Clippy змогу працювати із завантаженнями та медіа.
assistant-confirm = Підтверджувати дії
assistant-confirm-hint = Запитувати перед кожною зміною в цій розмові.
assistant-confirm-global = Уже вимагається загальними налаштуваннями.
assistant-context-used = { $used } з { $window } токенів ({ $percent }%)
assistant-context-tokens = { $used } токенів. Модель не повідомляє розмір вікна.
assistant-context-unknown = З’явиться після відповіді, якщо провайдер це повідомляє.
assistant-restore = Відновити типові
assistant-question-multiple = Оберіть усе, що підходить.
assistant-question-own = Або відповідайте своїми словами
assistant-question-confirm = Підтвердити
assistant-question-dismiss = Відхилити
assistant-question-unanswered = Без відповіді
assistant-tool-list-profiles = Перегляд профілів завантаження
assistant-tool-get-profile = Перевірка профілю завантаження
assistant-tool-set-favorite = Оновлення обраного
assistant-ask-set-favorite = Змінити обране?
assistant-op-missing = Завершено · файл не знайдено
assistant-op-unknown = Результат невідомий: ClipX закрили раніше
assistant-op-untitled = Без назви
assistant-op-locate = Знайти в бібліотеці
assistant-confirm-repeated = Це вже було зроблено раніше в цій розмові.
assistant-edit = Редагувати повідомлення
assistant-edit-send = Надіслати знову
assistant-message-delete = Видалити повідомлення
assistant-message-delete-title = Видалити це повідомлення?
assistant-message-delete-body = Його та все, що було після нього в цій розмові, буде вилучено. Завантаження, операції й файли залишаться.
assistant-hint-download = Завантажте відео як MP3…
assistant-hint-convert = Конвертуйте моє останнє завантаження в MP4…
assistant-hint-profile = Які в мене профілі завантаження?
assistant-hint-trim = Обріжте перші 30 секунд відео…
assistant-hint-recent = Що я нещодавно завантажував?
assistant-event-done = { $title } завершено
assistant-event-failed = { $title }: помилка
assistant-event-cancelled = { $title } скасовано
assistant-event-interrupted = { $title } перервано
assistant-clipping = Нарізаю
assistant-processing = Обробляю
assistant-working = Працюю над цим
assistant-connecting = Зводжу все докупи
assistant-tool-update-plan = Оновлюю план
assistant-plan = План
assistant-history-rename = Перейменувати розмову
assistant-command-download = Завантажити за адресою
assistant-command-convert = Конвертувати файл
assistant-command-compress = Стиснути файл
assistant-command-trim = Зберегти фрагмент
assistant-command-search = Шукати в бібліотеці
assistant-command-favorites = Показати вибране
assistant-command-help = Що вміє Clippy
assistant-pop-out = Відкрити в окремому вікні
assistant-dock = Повернути в головне вікно
assistant-op-attempt = Спроба { $count }
assistant-tool-create-profile = Створити профіль
assistant-tool-update-profile = Змінити профіль
assistant-tool-select-profile = Вибрати профіль
assistant-tool-delete-profile = Видалити профіль
assistant-ask-create-profile = Створити цей профіль?
assistant-ask-update-profile = Перезаписати налаштування цього профілю?
assistant-ask-select-profile = Зробити цей профіль активним?
assistant-ask-delete-profile = Видалити цей профіль?
clippy-temperature-example = Напр.: 0.7
clippy-max-tokens-example = Напр.: 4096
clippy-instructions-example = Напр.: Відповідай стисло й віддавай перевагу завантаженням у MP4.
assistant-sidebar-show = Показати розмови
assistant-sidebar-hide = Сховати розмови
pref-clippy-separate-window = Завжди відкривати в окремому вікні
pref-clippy-separate-window-info = Clippy відкривається в окремому вікні замість бічної панелі
assistant-history-pin = Закріпити
assistant-history-unpin = Відкріпити
assistant-history-pinned = Закріплені
assistant-history-more = Дії з розмовою
assistant-failed-auth = Помилка автентифікації
assistant-failed-rate = Досягнуто ліміту запитів
assistant-failed-connection = Проблема зі з’єднанням
assistant-failed-model = Несумісна модель
assistant-failed-context = Розмова задовга
assistant-failed-request = Некоректний запит
assistant-failed-details = Технічні подробиці
assistant-failed-copy = Копіювати подробиці
assistant-tool-remove-from-library = Видалення з бібліотеки
assistant-tool-delete-media-files = Видалення файлів
assistant-ask-remove-from-library = Прибрати з бібліотеки?
assistant-ask-delete-media-files = Видалити ці файли?
assistant-removal-keeps = Файли залишаться на комп’ютері. ClipX лише забуде про них.
assistant-removal-deletes = Файли буде переміщено в системний кошик і прибрано з бібліотеки.
assistant-removal-total = Медіа: { $items } · Файли: { $files } · { $size }
assistant-removal-no-file = Файлу на диску немає
assistant-removal-remove = Прибрати з бібліотеки
assistant-removal-delete = Видалити файл
assistant-op-removed = Прибрано з бібліотеки
assistant-op-deleted = Файл видалено
assistant-failed-dismiss = Закрити повідомлення
assistant-confirm-allow = Дозволити
assistant-confirm-cancel = Скасувати
assistant-notice-stopped = Зупинено
assistant-notice-length = Відповідь досягла ліміту токенів
assistant-notice-refused = Модель відмовилася відповідати
assistant-notice-limit = Зупинено після надто багатьох викликів інструментів
assistant-tool-arguments = Аргументи
assistant-tool-result = Результат
assistant-tool-list-downloads = Перегляд бібліотеки
assistant-tool-get-download = Перевірка завантаження
assistant-tool-start-download = Початок завантаження
assistant-tool-wait-for-download = Очікування завантаження
assistant-tool-wait-for-operation = Очікування операції
assistant-tool-cancel-download = Скасування завантаження
assistant-tool-retry-download = Повтор завантаження
assistant-tool-list-operations = Список операцій
assistant-tool-get-operation = Перевірка операції
assistant-tool-convert-media = Конвертування файлу
assistant-tool-compress-media = Стиснення файлу
assistant-tool-trim-media = Обрізання файлу
assistant-tool-cancel-operation = Скасування операції
assistant-ask-start-download = Почати це завантаження?
assistant-ask-cancel-download = Скасувати це завантаження?
assistant-ask-retry-download = Повторити це завантаження?
assistant-ask-convert-media = Конвертувати цей файл?
assistant-ask-compress-media = Стиснути цей файл?
assistant-ask-trim-media = Обрізати цей файл?
assistant-ask-cancel-operation = Скасувати цю операцію?
assistant-op-queued = У черзі
assistant-op-downloading = Завантаження
assistant-op-processing = Обробка
assistant-op-running = Виконується
assistant-op-done = Завершено
assistant-op-failed = Помилка
assistant-op-cancelled = Скасовано
assistant-op-paused = Призупинено
clippy-error-context = Розмова задовга для моделі. Почніть нову.
clippy-error-tools = Ця модель не підтримує інструменти. Виберіть іншу.
clippy-model-unverified = Не вдалося підтвердити, що модель підтримує чат та інструменти.

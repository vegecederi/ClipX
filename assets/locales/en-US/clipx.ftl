# ClipX — English (United States) localization (en-US)
# Fallback locale for all translations.

## Navigation
nav-section-library = Library
nav-section-types = Types
nav-section-tools = Tools
nav-downloads = Downloads
nav-queue = Queue
nav-completed = Completed
nav-history = History
nav-video = Video
nav-audio = Audio
nav-playlists = Playlists
nav-other = Other
nav-terminal = Terminal
nav-settings = Settings

## Split button & primary actions
action-new-download = New download
action-smart-download = Smart download
action-smart-download-desc = Download from clipboard using default preferences
action-custom-download = Custom download
action-custom-download-desc = Choose format, quality and destination first
action-search = Search
action-filter = Filter
action-clear-search = Clear search
action-paste-url-placeholder = Paste a video URL...
action-search-placeholder = Search downloads...
action-download = Download
action-add-to-queue = Add to queue
action-close = Close
action-cancel = Cancel
action-save = Save
action-ok = OK
action-confirm = Confirm
action-browse = Browse
action-copy = Copy
action-copied = Copied
action-reset-default = Reset to default

## Download item context menu & actions
ctx-open-file = Open file
ctx-open-folder = Open containing folder
ctx-copy-url = Copy URL
ctx-copy-title = Copy title
ctx-copy-path = Copy file path
ctx-open-source = Open source page
ctx-rename = Rename
ctx-properties = Properties
ctx-download-again = Download again
ctx-remove-from-list = Remove from list
ctx-remove-from-queue = Remove from queue
ctx-delete-file = Delete file
ctx-pause = Pause
ctx-resume = Resume
ctx-cancel = Cancel
ctx-retry = Retry
ctx-start-now = Start now
ctx-move-up = Move up
ctx-move-down = Move down
ctx-view-error = View error details
ctx-view-in-terminal = View in Terminal

## Download states
status-ready = Ready
status-downloading = Downloading
status-completed = Completed
status-processing = Processing
status-extracting = Extracting metadata
status-queued = Queued
status-paused = Paused
status-failed = Failed
status-cancelled = Cancelled
status-connecting = Connecting
status-merging = Merging
status-converting = Converting

## Filter labels
filter-all-media = All media
filter-all = All
filter-active = Active
filter-queued = Queued
filter-completed = Completed
filter-failed = Failed

## Contextual search placeholders
search-downloads = Search downloads
search-queue = Search queue
search-completed = Search completed downloads
search-history = Search history
search-video = Search videos
search-audio = Search audio
search-playlists = Search playlists
search-other = Search files
search-terminal = Search terminal
placeholder-filename = Enter a filename...
placeholder-folder = Select a folder...

## Pluralized & dynamic messages
active-downloads =
    { $count ->
        [one] { $count } active download
       *[other] { $count } active downloads
    }
queued-downloads =
    { $count ->
        [one] { $count } queued
       *[other] { $count } queued
    }
completed-files =
    { $count ->
        [one] { $count } completed file
       *[other] { $count } completed files
    }
selected-items =
    { $count ->
        [one] { $count } item selected
       *[other] { $count } items selected
    }
download-completed-msg = Download completed: { $title }
download-failed-msg = Could not download { $title }.
download-progress-msg = { $progress }% complete
download-added-msg = Added to queue: { $title }
download-duplicate-msg = Already in downloads: { $title }
file-missing-msg = File not found on disk: { $path }
no-downloads-found = No downloads found

## Empty states
empty-downloads-title = No downloads
empty-downloads-desc = Your downloads will appear here.
empty-queue-title = No queued downloads
empty-queue-desc = Queued downloads will appear here.
empty-completed-title = No completed downloads
empty-completed-desc = Completed downloads will appear here.
empty-history-title = No download history
empty-history-desc = Your download history will appear here.
empty-video-title = No video downloads
empty-video-desc = Video downloads will appear here.
empty-audio-title = No audio downloads
empty-audio-desc = Extracted and audio-only downloads will appear here.
empty-playlists-title = No playlist downloads
empty-playlists-desc = Playlist downloads will appear here.
empty-other-title = No other downloads
empty-other-desc = Other downloaded files will appear here.
empty-search-title = No results found
empty-search-desc = Try a different search.
empty-filter-title = No matching downloads
empty-terminal-title = No process output
empty-terminal-desc = Process output will appear here.

## Tray & notifications
tray-show = Show ClipX
tray-quit = Quit ClipX
notif-completed-title = Download completed
notif-failed-title = Download failed
notif-clipboard-title = Media link detected
notif-clipboard-body = Click New download to start downloading from clipboard.

## Status bar
statusbar-dock-left = Dock Left
statusbar-dock-right = Dock Right
statusbar-hide = Hide
statusbar-toggle-sidebar-tooltip = Toggle sidebar (Ctrl+B)
statusbar-settings-tooltip = Open Settings
statusbar-notifications-tooltip = Notifications
statusbar-speed-tooltip = Current download speed
statusbar-status-tooltip = Application status

## Settings — Main sections
settings-title = Settings
settings-section-general = General
settings-section-appearance = Appearance
settings-section-downloads = Downloads
settings-section-advanced = Advanced
settings-section-about = About

## Settings — Subsections
settings-sub-theme = Theme
settings-sub-metadata = Download metadata
settings-sub-statusbar = Status bar
settings-sub-network = Network
settings-sub-behavior = Download behavior
settings-sub-postprocessing = Post-processing
settings-sub-tools = Tools and diagnostics
settings-sub-terminal = Terminal

## Settings — General
pref-language = Language
pref-language-info = Changes the interface language. System default follows your operating system locale.
pref-language-system = System default
pref-clipboard = Check clipboard on focus
pref-clipboard-info = Automatically checks the clipboard for supported media links when ClipX gains focus.
pref-notifications = Desktop notifications
pref-notifications-info = Shows system notifications when downloads complete or fail.
pref-minimize = Minimize on close
pref-minimize-info = Keeps ClipX running in the background when its window is closed.
pref-open-double-click = Open files on double-click
pref-open-double-click-info = Opens completed files using the default system application when double-clicked.
pref-open-enter = Open files with Enter
pref-open-enter-info = Opens the selected completed file when Enter is pressed.

## Settings — Appearance
pref-theme = Theme
pref-theme-light = Light
pref-theme-dark = Dark
pref-accent = Accent color
pref-accent-info = Changes the primary accent color used throughout the interface.
pref-accent-invalid = Enter a valid hex color (#RRGGBB).
pref-reduce-motion = Reduce Motion
pref-reduce-motion-info = Reduces non-essential interface animations.
pref-meta-show = Show technical metadata
pref-meta-format = Show file format
pref-meta-resolution = Show resolution
pref-meta-fps = Show frame rate
pref-meta-codecs = Show codecs
pref-meta-bitrate = Show bitrate
pref-meta-size = Show file size
pref-meta-duration = Show duration
pref-meta-author = Show channel or author
pref-meta-platform = Show source platform
pref-meta-date = Show completion date
pref-sb-sidebar = Sidebar toggle
pref-sb-status = Application status
pref-sb-speed = Download speed
pref-sb-alerts = Notifications
pref-sb-settings = Settings shortcut
pref-sb-reset = Reset status bar layout

## Settings — Downloads
pref-folder = Default folder
pref-folder-info = Destination directory where completed downloads are saved.
pref-limit = Simultaneous downloads
pref-limit-info = Maximum number of downloads that can run at the same time.
pref-video-format = Preferred video format
pref-audio-format = Preferred audio format
pref-height = Preferred height

## Settings — Advanced · Network
pref-limit-speed = Limit download speed
pref-limit-speed-info = Applies a per-download speed cap using yt-dlp --limit-rate (not a global network limit).
pref-speed-limit = Download speed limit
pref-concurrent-fragments = Concurrent fragments
pref-concurrent-fragments-info = Number of fragments downloaded in parallel per download.
pref-timeout = Connection timeout
pref-timeout-info = Socket connection and read timeout in seconds.
pref-retries = Download retries
pref-fragment-retries = Fragment retries
pref-proxy = Proxy
pref-proxy-info = Optional HTTP or SOCKS proxy URL passed to yt-dlp. Credentials are never logged.
pref-proxy-placeholder = http://host:port or socks5://host:port

## Settings — Advanced · Download behavior
pref-resume = Resume incomplete downloads
pref-keep-partial = Keep partial files
pref-restrict-filenames = Restrict filenames
pref-embed-metadata = Embed metadata
pref-embed-thumbnail = Embed thumbnail
pref-embed-subtitles = Embed subtitles
pref-write-description = Write description file
pref-write-info-json = Write metadata JSON

## Settings — Advanced · Post-processing
pref-keep-original = Keep original files
pref-audio-quality = Preferred audio quality
pref-audio-codec = Preferred audio codec
pref-ffmpeg-threads = FFmpeg threads
pref-auto = Auto

## Settings — Advanced · Tools & diagnostics
pref-ytdlp-path = yt-dlp executable
pref-ffmpeg-path = FFmpeg executable
pref-ffprobe-path = FFprobe executable
pref-path-auto = Auto-detected
pref-check-updates = Check for yt-dlp updates
pref-update-ytdlp = Update yt-dlp
pref-open-logs = Open logs folder
pref-clear-thumbs = Clear thumbnail cache
pref-copy-diag = Copy diagnostic information
pref-verbose = Verbose output
pref-verbose-info = Enables detailed yt-dlp diagnostic logging in Terminal and logs.
tool-not-found = Not found
tool-system-managed = Managed by system package manager
tool-checking = Checking...
tool-updating = Updating...
tool-cache-cleared = Thumbnail cache cleared.
tool-diag-copied = Diagnostic information copied to clipboard.

## Settings — Advanced · Terminal
pref-terminal-enable = Enable Terminal
pref-terminal-enable-info = Shows the integrated Terminal tool with live yt-dlp and FFmpeg output.
pref-terminal-autoscroll = Auto-scroll
pref-terminal-wordwrap = Word wrap
pref-terminal-scrollback = Scrollback limit
pref-terminal-preserve = Preserve session logs
pref-terminal-font-size = Terminal font size

## Terminal page
terminal-title = Terminal
terminal-all-processes = All processes
terminal-search-placeholder = Search output...
terminal-copy-output = Copy output
terminal-export-log = Export log
terminal-clear = Clear terminal
terminal-autoscroll = Auto-scroll
terminal-wordwrap = Word wrap
terminal-scroll-bottom = Scroll to bottom
terminal-empty = No process output yet. Start a download to inspect live yt-dlp output.
terminal-export-notice = Log exported. Review the file before sharing to ensure no private data remains.
terminal-disabled-title = Terminal is disabled
terminal-disabled-desc = Enable Terminal in Settings to inspect live yt-dlp process output.

## Dialogs
dialog-enable-terminal-title = Enable advanced terminal?
dialog-enable-terminal-desc = The Terminal provides direct access to yt-dlp process output and diagnostic information. It is intended for advanced users.
dialog-enable-terminal-warn-1 = Process output may contain URLs, local file paths and technical information.
dialog-enable-terminal-warn-2 = Verbose output may increase memory and storage usage.
dialog-enable-terminal-warn-3 = Exported logs may contain private information.
dialog-enable-terminal-warn-4 = Terminal output is intended for troubleshooting and advanced diagnostics.
dialog-enable-terminal-confirm = Enable Terminal

dialog-delete-title = Delete file from disk?
dialog-delete-desc = Are you sure you want to delete "{ $title }" from disk?
dialog-delete-confirm = Delete file

dialog-remove-title = Remove from library?
dialog-remove-confirm = Remove

notice-already-active = Already downloading or queued
notice-terminal-copied = Terminal output copied (sensitive tokens redacted)
notice-terminal-empty-export = No terminal output to export

dialog-quit-title = Active downloads in progress
dialog-quit-desc =
    { $count ->
        [one] There is { $count } active download. Quitting now will cancel it.
       *[other] There are { $count } active downloads. Quitting now will cancel them.
    }
dialog-quit-confirm = Quit ClipX

dialog-rename-title = Rename download
dialog-rename-placeholder = New title...
dialog-error-title = Error details

## Custom download panel
custom-title = Custom download
custom-mode-video = Video
custom-mode-audio = Audio
custom-format = Format
custom-quality = Quality
custom-destination = Destination
custom-loading = Fetching media metadata...
custom-start = Start download

## Properties panel
props-title = Properties
props-field-title = Title
props-field-url = Source URL
props-field-platform = Platform
props-field-author = Channel / Author
props-field-path = File path
props-field-format = Format
props-field-codecs = Codecs
props-field-resolution = Resolution
props-field-fps = Frame rate
props-field-bitrate = Bitrate
props-field-duration = Duration
props-field-size = File size
props-field-status = Status
props-field-completed = Completed at

## About section
about-description = ClipX is a modern, lightweight media download manager powered by Rust, GPUI and yt-dlp.
about-built-with = Built with
about-build-info = Build information
about-project-credits = Project and credits
about-app-version = Application version
about-build-profile = Build profile
about-target-arch = Target architecture
about-os = Operating system
about-display-backend = Display backend
about-git-commit = Git commit
about-rustc-version = Rust compiler
about-ytdlp-version = yt-dlp version
about-ffmpeg-version = FFmpeg version
about-ffprobe-version = FFprobe version
about-copy-sysinfo = Copy system information
about-sysinfo-copied = System information copied to clipboard.
about-third-party = Third-party licenses
about-license = License
about-repository = Repository
about-issues = Issue tracker
about-quit = Quit ClipX
about-tech-rust = Systems language and core runtime
about-tech-gpui = GPU-accelerated desktop UI framework
about-tech-gpui-component = UI component primitives for GPUI
about-tech-ytdlp = Media extraction and download engine
about-tech-ffmpeg = Media muxing, conversion and probing
about-tech-tokio = Asynchronous runtime for process I/O
about-tech-sqlite = Local persistence for settings and history

## v26.2 — Settings window, Auto-Retry, Organization, Context Menu & Playlists
settings-search-placeholder = Search settings...
settings-no-results = No settings match your search.
settings-cat-general = General
settings-cat-appearance = Appearance
settings-cat-downloads = Downloads
settings-cat-network = Network
settings-cat-advanced = Advanced
settings-cat-terminal = Terminal
settings-cat-about = About

pref-auto-retry = Auto-Retry failed downloads
pref-auto-retry-info = Automatically retries temporary network failures with progressive backoff (permanent errors are not retried).
pref-max-auto-retries = Maximum auto-retries
pref-max-auto-retries-info = Maximum number of automatic retry attempts per failed download.
pref-organize-by-type = Organize downloads by type
pref-organize-by-type-info = Automatically saves files in Videos, Audio, Playlists and Other subfolders under your downloads root.
retry-attempt-status = Retry { $attempt }/{ $max } · in { $secs }s
ctx-cancel-retry = Cancel retry

ctx-paste-url = Paste URL
ctx-select-all = Select all
ctx-pause-all = Pause all
ctx-resume-all = Resume all
ctx-retry-failed = Retry failed downloads
ctx-clear-completed = Clear completed
ctx-open-downloads-folder = Open downloads folder

playlist-mode-single = Single video only
playlist-mode-all = Entire playlist
playlist-mode-select = Select videos
playlist-select-all = Select all
playlist-deselect-all = Deselect all
playlist-count =
    { $count ->
        [one] { $count } video
       *[other] { $count } videos
    }
settings-open-file = Edit in settings.toml
panel-source = Source
panel-output = Output
panel-subtitles = Subtitles
panel-off = Off
panel-filename = File name
panel-playlist-hint = Entire playlist · quality based on first item

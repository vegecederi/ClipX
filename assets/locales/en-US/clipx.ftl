# ClipX — English (United States) localization (en-US)
# Fallback locale for all translations.

## Navigation
nav-section-library = Library
nav-section-tools = Tools
nav-downloads = Downloads
nav-favorites = Favorites
nav-history = History
nav-video = Video
nav-audio = Audio
nav-playlists = Playlists
nav-other = Other
nav-terminal = Terminal
nav-converter = Converter
nav-compressor = Compressor
nav-settings = Settings

## Split button & primary actions
action-new-download = New download
no-link-title = No link detected
no-link-message = No valid media URL was found in your clipboard. Copy a link and try again.
action-smart-download = Smart download
action-smart-download-desc = Download from clipboard using default preferences
action-custom-download = Custom download
action-custom-download-desc = Choose format, quality and destination first
action-batch-download = Batch download
action-batch-download-soon = Coming soon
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
action-reset = Reset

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
ctx-convert-media = Convert media
ctx-compress-media = Compress media
ctx-remove-from-history = Remove from history
ctx-cancel-all = Cancel all
ctx-delete-file = Delete file
ctx-delete-playlist = Delete playlist
ctx-delete-selected = Delete selected
ctx-pause-selected = Pause downloads
ctx-resume-selected = Resume downloads
ctx-retry-selected = Retry failed
ctx-copy-urls = Copy links
ctx-pause = Pause
ctx-resume = Resume
ctx-cancel = Cancel
ctx-retry = Retry
ctx-start-now = Start now
ctx-move-up = Move up
ctx-move-down = Move down
ctx-view-error = View error details
ctx-view-in-terminal = View in Terminal
ctx-tools = Tools

## Download states
status-ready = Ready
status-downloading = Downloading
status-completed = Completed
status-processing = Processing
status-extracting = Extracting metadata
ctx-remove-queued = Remove from pending
status-queued = Pending
ctx-download-priority = Download priority
priority-high = High
priority-normal = Normal
priority-low = Low
priority-high-tooltip = High priority
priority-low-tooltip = Low priority
priority-active-note = Priority updated. Active downloads keep running without restart.
status-paused = Paused
status-failed = Failed
status-cancelled = Cancelled
status-connecting = Connecting
status-merging = Merging
status-converting = Converting
progress-eta-left = { $time } left

## Filter labels
filter-all-media = All media
filter-all = All
filter-active = Active
filter-queued = Pending
filter-completed = Completed
filter-failed = Failed

## Contextual search placeholders
search-downloads = Search downloads
search-favorites = Search favorites
search-history = Search history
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
        [one] { $count } pending
       *[other] { $count } pending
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
download-added-msg = Added to downloads: { $title }
download-duplicate-msg = Already in downloads: { $title }
file-missing-msg = File not found on disk: { $path }
no-downloads-found = No downloads found

## Empty states
empty-downloads-title = No downloads
empty-downloads-desc = Your downloads will appear here.
empty-favorites-title = No favorites yet
empty-favorites-desc = Star a completed download to keep it here.
empty-history-title = No download history
empty-history-desc = Your download history will appear here.
empty-playlists-title = No playlist downloads
empty-search-title = No results found
empty-search-desc = Try a different search.
empty-filter-title = No matching downloads
empty-terminal-title = No process output
empty-terminal-desc = Process output will appear here.

## Tray & notifications
tray-toggle = Show/Hide ClipX
tray-open-downloads = Open Downloads Folder
tray-quit = Quit ClipX
notif-completed-title = Download completed
notif-failed-title = Download failed
notif-clipboard-title = Media link detected
notif-clipboard-body = Click New download to start downloading from clipboard.

## Status bar
statusbar-dock-left = Dock Left
statusbar-dock-right = Dock Right
statusbar-hide = Hide
statusbar-hide-bar = Hide status bar
pref-sb-show = Show status bar
statusbar-collapse-sidebar-tooltip = Collapse sidebar
statusbar-expand-sidebar-tooltip = Expand sidebar
statusbar-settings-tooltip = Open Settings
statusbar-speed-tooltip = Current download speed
statusbar-status-tooltip = Application status

## Notifications popover
tip-titlebar-settings = Settings
notif-event-completed = Download completed
notif-event-failed = Download failed
notif-event-warning = Warning
notif-event-info = Information

## Settings — Main sections
settings-title = Settings
settings-section-general = General
settings-section-appearance = Appearance
settings-section-downloads = Downloads
settings-section-advanced = Advanced
settings-section-about = About

## Settings — Subsections
settings-sub-theme = Theme
settings-sub-fonts = Fonts
settings-sub-metadata = Download metadata
settings-sub-statusbar = Status bar
settings-sub-network = Network
settings-sub-behavior = Download behavior
settings-sub-postprocessing = Post-processing
settings-sub-tools = Tools and diagnostics
settings-sub-tools-general = General
settings-sub-tools-converter = Converter
settings-sub-tools-compressor = Compressor
settings-sub-tools-diagnostics = Diagnostics
settings-sub-terminal = Terminal

## Settings — General
pref-language = Language
pref-language-info = Changes the interface language. System default follows your operating system locale.
pref-language-system = System default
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
pref-theme-system = System
pref-theme-default-dark = Default Dark
pref-theme-default-light = Default Light
pref-theme-light = Light
pref-theme-dark = Dark
pref-accent = Accent color
pref-accent-info = Changes the primary accent color used throughout the interface.
pref-accent-invalid = Enter a valid hex color (#RRGGBB).
pref-reduce-motion = Reduce Motion
pref-reduce-motion-info = Reduces non-essential interface animations.
pref-primary-font = Primary font
pref-primary-font-info = Used for interface text, buttons, inputs, menus, tooltips, dialogs, and the status bar.
pref-secondary-font = Secondary font
pref-ui-font-size = UI Font Size
pref-ui-font-size-info = Base size of the interface text. Headings and secondary text scale with it.
pref-secondary-font-info = Used for sidebar group headers, section headings, and list headers. Monospace stays active in the Terminal output.
pref-meta-show = Show technical metadata
pref-meta-type-icons = Show media type icons
pref-meta-type-icons-info = Display media type icons next to media titles.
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
pref-sb-update = Update indicator
pref-sb-settings = Settings shortcut
pref-sb-reset = Reset status bar layout
pref-sb-reset-desc = Restore the default status bar arrangement.

## Settings — Downloads
pref-folder = Default folder
pref-folder-info = Destination directory where completed downloads are saved.
pref-limit = Maximum concurrent downloads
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
dialog-delete-file-desc = "{ $title }" will be moved to the system trash (or permanently deleted) and removed from ClipX.
dialog-delete-confirm = Delete file
dialog-delete-playlist-confirm = Delete playlist
dialog-delete-multi-title = Delete { $count } items from disk?
dialog-delete-multi-files-only = The { $files } selected file(s) will be moved to the system trash (or permanently deleted) and removed from ClipX.
dialog-delete-multi-playlists-only = The { $playlists } selected playlist(s) and their downloaded files will be moved to the system trash (or permanently deleted) and removed from ClipX.
dialog-delete-multi-mixed = { $files } file(s) and { $playlists } playlist(s) will be moved to the system trash (or permanently deleted) and removed from ClipX.
dialog-delete-multi-confirm = Delete all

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
props-section-general = General
props-section-media = Media
props-section-file = File
props-section-dates = Dates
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
props-field-added = Added
props-field-completed = Completed
props-field-folder = Destination folder
props-field-total-videos = Total videos
props-field-selected-videos = Selected videos
props-field-completed-videos = Completed
props-field-failed-videos = Failed
props-field-total-size = Accumulated size

## About section
about-description = ClipX is a modern, lightweight media download manager powered by Rust, GPUI and yt-dlp.
about-built-with = Built with
about-build-info = Build information
about-project-credits = Project and credits
about-app-version = Application version
about-version-arch = Version { $version } ({ $arch })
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
settings-cat-notifications = Notifications
settings-section-notifications = Native notifications
pref-notif-enabled = Enable native notifications
pref-notif-enabled-info = Shows operating system notifications for completed and failed operations.
pref-notif-downloads = Download notifications
pref-notif-downloads-info = Notify when downloads or playlists finish.
pref-notif-conversions = Conversion notifications
pref-notif-conversions-info = Notify when media conversions finish.
pref-notif-compressions = Compression notifications
pref-notif-compressions-info = Notify when media compressions finish.
pref-notif-errors = Error notifications
pref-notif-errors-info = Notify when a download, conversion, or compression fails.
pref-notif-when-focused = Notify when ClipX is focused
pref-notif-when-focused-info = Also send native system notifications while the main window is focused.
notif-playlist-completed = Playlist download completed
notif-batch-conv-completed = Batch conversion completed
notif-batch-cmp-completed = Batch compression completed
settings-cat-downloads = Downloads
settings-cat-storage = Storage
settings-sub-storage-disk = Disk space
settings-sub-storage-usage = ClipX storage usage
settings-cat-network = Network
settings-cat-advanced = Advanced
settings-cat-terminal = Terminal
settings-cat-tools = Tools
settings-cat-about = About

pref-auto-retry = Auto-Retry failed downloads
pref-auto-retry-info = Automatically retries temporary network failures with progressive backoff (permanent errors are not retried).
pref-auto-paste-links = Automatically paste links
pref-auto-paste-links-info = Automatically inserts media links from the clipboard when opening New Download.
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

## Metadata extraction overlay dialog
meta-dialog-title = Analyzing media
meta-stage-platform = Identifying platform
meta-stage-metadata = Fetching metadata
meta-stage-formats = Checking available formats
meta-stage-playlist = Analyzing playlist
meta-stage-prepare = Preparing download
notice-clipboard-empty = Clipboard is empty — paste a media URL
notice-clipboard-invalid = Clipboard does not contain a valid URL

## Tooltips
tip-paste-url = Paste URL
tip-dismiss = Dismiss
tip-close-search = Close search
tip-search = Search
tip-cancel-lookup = Cancel lookup
tip-open-file = Open file
tip-open-destination = Open destination
tip-view-error = View error
tip-resume-retry = Resume / retry
tip-pause-download = Pause download
tip-cancel-download = Cancel download
tip-copy-value = Copy value
tip-minimize = Minimize
tip-maximize = Maximize
tip-restore = Restore
tip-close = Close
tip-choose-folder = Choose folder
tip-choose-executable = Choose executable
meta-media-fallback = Media

## Media identification badges
media-badge-audio = { $format } Audio
media-badge-audio-generic = Audio
media-badge-video = { $format } Video
media-badge-video-generic = Video
media-badge-playlist = Playlist
media-badge-other = { $format } File
media-badge-other-generic = File

## Playlist collection & selector
playlist-selected-count = { $selected } of { $total } selected
playlist-unavailable = Unavailable
playlist-partial-count = { $done }/{ $selected } ({ $total } total)

## Contextual filters and sorting
filter-group-type = Media type
filter-group-format = File format
filter-group-state = State
filter-group-status = Status
filter-group-platform = Platform
filter-group-resolution = Resolution
filter-group-sort = Sort by
filter-all-types = All types
filter-all-formats = All formats
filter-all-states = All states
filter-all-downloads = All downloads
filter-all-platforms = All platforms
filter-all-resolutions = All resolutions
filter-sort-added = Date added
filter-sort-name = Name
filter-sort-size = Size
filter-sort-duration = Duration
filter-order-asc = Ascending
filter-order-desc = Descending
filter-reset = Reset filters
filter-group-period = Period
history-period-all = All dates
history-period-today = Today
history-period-yesterday = Yesterday
history-period-7d = Last 7 days
history-period-30d = Last 30 days
history-period-earlier = Earlier

## History view
history-group-today = Today
history-group-yesterday = Yesterday
history-group-earlier = Earlier
history-clear-button = Clear history
dialog-clear-history-title = Clear download history?
dialog-clear-history-desc = This will permanently remove all entries from your download history. Downloaded files will not be deleted.
dialog-clear-history-confirm = Clear history
tip-clear-search = Clear search

## Friendly download errors
err-js-runtime-missing = YouTube requires a JavaScript runtime (Deno or Node.js) to decrypt stream URLs. Install Deno or check Tools in Settings.
err-http-403-expired = Server refused the media URL (HTTP 403). ClipX will refresh metadata and retry when Auto-Retry is enabled. See Terminal for details.

## Unified download flow & completed actions
pref-new-download-behavior = New download behavior
pref-new-download-behavior-desc = Choose the default download method when starting a new download.
behavior-ask = Always ask
behavior-smart = Smart download
behavior-custom = Custom download
behavior-batch = Batch download
tip-more-options = More options
tip-play-first = Play first available item
tip-playlist-tracks = Playlist tracks
ctx-delete-files = Delete files
dialog-delete-playlist-title = Delete playlist files from disk?
dialog-delete-playlist-desc = Only the { $count } downloaded file(s) associated with "{ $title }" will be moved to the system trash (or deleted) and removed from ClipX.
playlist-no-playable-files = No downloaded files available for playback
playlist-file-missing = File no longer exists on disk
panel-choose-mode = Choose how to download

## New download wizard window
wizard-step-method = Method
wizard-step-configure = Configure
wizard-step-review = Review
wizard-continue = Continue
wizard-back = Back
wizard-section-playlist = Playlist content
wizard-section-format = Format and quality
wizard-section-file = File and destination
wizard-review-type = Media type
wizard-review-output = Output format
wizard-review-quality = Quality
wizard-review-items = Selected items
wizard-review-folder = Destination folder
wizard-review-size = Estimated size
wizard-media-type-video = Video
wizard-media-type-audio = Audio
wizard-media-type-playlist = Playlist
wizard-playlist-total-items = { $count } items in playlist
smart-playlist-disabled-desc = Playlists require custom configuration.
playlist-popover-title = Playlist media
playlist-items-count =
    { $count ->
        [one] { $count } item
       *[other] { $count } items
    }
playlist-popover-available =
    { $count ->
        [one] { $count } available file
       *[other] { $count } available files
    }
playlist-popover-search = Search playlist media...
playlist-popover-open-folder = Open playlist folder
playlist-popover-empty-search = No matching files found

## Rename validation and errors
err-rename-active = Cannot rename while download or post-processing is active.
err-rename-invalid = Invalid name. Enter a valid file or folder name.
err-rename-exists = A file or folder with this name already exists.
err-rename-failed = Could not rename on disk: { $reason }

## Media Converter
conv-drop-title = Drop media files here
conv-drop-desc = Or click Open Media to convert local videos and audio.
conv-convert-selected = Convert selected
conv-convert-all = Convert all
conv-queue-title = Added media
conv-output-settings = Output settings
conv-open-source-folder = Open original folder
conv-copy-name = Copy file name
conv-copy-source-path = Copy source path
conv-copy-output-path = Copy converted path
conv-cancel = Cancel
conv-cancel-all = Cancel all
conv-clear-completed = Clear completed
conv-retry = Retry
conv-remove = Remove
conv-open-file = Open file
conv-open-folder = Open folder
conv-settings-title = Conversion settings
conv-format = Output format
conv-format-video = Video
conv-format-audio = Audio
conv-format-animated = Animated images
conv-resolution = Resolution
conv-fps = Frame rate (FPS)
conv-video-codec = Video codec
conv-audio-codec = Audio codec
conv-video-bitrate = Video bitrate
conv-audio-bitrate = Audio bitrate
conv-quality = Compression quality
conv-quality-high = High (CRF 18)
conv-quality-balanced = Balanced (CRF 23)
conv-quality-compact = Compact (CRF 28)
conv-quality-small = Small (CRF 32)
conv-preserve-metadata = Preserve metadata
conv-preserve-subtitles = Preserve subtitles
conv-extract-audio = Extract audio only
conv-remux = Remux without re-encoding
conv-remux-desc = Copies streams directly when compatible with the container
conv-accel-mode = Acceleration
conv-accel-auto = Automatic
conv-accel-hw = Hardware acceleration
conv-accel-sw = Software encoding
conv-accel-detected = Detected: { $backends }
conv-accel-none = Software only (no validated HW encoder)
conv-output-folder = Destination folder
conv-browse = Browse
conv-original = Original
conv-auto = Auto
conv-state-pending = Ready
conv-state-queued = Queued
conv-state-converting = Converting
conv-state-completed = Completed
conv-state-failed = Failed
conv-state-cancelled = Cancelled
conv-eta = ETA { $time }
conv-elapsed = { $time } elapsed
conv-fallback-sw = Software fallback
conv-ffmpeg-unavailable = FFmpeg was not found. Install FFmpeg or configure its path in Settings.
conv-notif-completed = Conversion completed
conv-notif-failed = Conversion failed
conv-empty-title = No files in converter queue
conv-empty-desc = Drag and drop local media files or use Convert media from any download menu.
conv-file-picker-title = Select media files to convert

## Settings — Tools section
settings-tools-converter-enabled = Show Converter
settings-tools-converter-enabled-desc = Display the Media Converter tab under Tools in the sidebar
settings-tools-compressor-enabled = Show Compressor
settings-tools-compressor-enabled-desc = Display the Media Compressor tab under Tools in the sidebar
settings-tools-terminal-enabled = Show Terminal
settings-tools-terminal-enabled-desc = Display the Terminal tab under Tools in the sidebar
settings-tools-output-dir = Default converted folder
settings-tools-output-dir-desc = Destination folder used for converted media (default: Documents/ClipX/Converted)
settings-tools-cmp-output-dir = Default compressed folder
settings-tools-cmp-output-dir-desc = Destination folder used for compressed media (default: Documents/ClipX/Compressed)
settings-tools-accel = Default acceleration mode
settings-tools-accel-desc = Shared by Converter and Compressor: choose automatic hardware detection, force hardware, or always use software encoding
settings-tools-max-concurrent = Maximum concurrent jobs
settings-tools-max-concurrent-desc = Shared limit for simultaneous FFmpeg conversion or compression jobs

## Terminal source filter
terminal-source-all = All sources
terminal-source-ytdlp = yt-dlp
terminal-source-ffmpeg = FFmpeg

## Media Compressor
cmp-drop-title = Drop media files to compress
cmp-drop-desc = Drag and drop videos or audio — or click Open Media to reduce file size.
cmp-queue-title = Added media
cmp-queue-count-one = 1 file ready
cmp-queue-count-many = { $count } files ready
cmp-queue-compressing = Compressing ({ $done }/{ $total })
cmp-overall-progress = { $done }/{ $total } completed
cmp-clear-completed = Clear completed
cmp-compress-selected = Compress selected
cmp-compress-all = Compress all
cmp-cancel-all = Cancel all
cmp-cancel = Cancel
cmp-retry = Retry
cmp-remove = Remove
cmp-open-file = Open file
cmp-open-folder = Open folder
cmp-open-source-folder = Open original folder
cmp-copy-name = Copy file name
cmp-copy-source-path = Copy source path
cmp-copy-output-path = Copy compressed path
cmp-apply-compatible = Apply to compatible
cmp-settings-title = Compression settings
cmp-mode = Compression mode
cmp-mode-quality = Quality
cmp-mode-balanced = Balanced
cmp-mode-max = Maximum Compression
cmp-mode-custom = Custom
cmp-video-codec = Video codec
cmp-crf = Quality (CRF)
cmp-video-bitrate = Video bitrate
cmp-target-size = Target size (MB)
cmp-target-size-none = Auto
cmp-resolution = Resolution
cmp-fps = Frame rate (FPS)
cmp-preset = Encoding preset
cmp-keep-aspect = Preserve aspect ratio
cmp-accel-mode = Acceleration
cmp-audio-codec = Audio codec
cmp-audio-bitrate = Audio bitrate
cmp-audio-vbr = Variable bitrate (VBR)
cmp-sample-rate = Sample rate
cmp-channels = Channels
cmp-channels-mono = Mono (1)
cmp-channels-stereo = Stereo (2)
cmp-image-format = Output format
cmp-image-same = Same as original
cmp-image-quality = Image quality
cmp-lossless = Lossless compression
cmp-preserve-transparency = Preserve transparency
cmp-alpha-warning = JPEG does not support transparency; transparent pixels will be flattened.
cmp-preserve-metadata = Preserve metadata
cmp-original = Original
cmp-auto = Auto
cmp-copy = Copy
cmp-output-folder = Destination folder
cmp-browse = Browse
cmp-comparison-title = File size comparison
cmp-original-size = Original size
cmp-estimated-size = Estimated size
cmp-estimated-reduction = Estimated reduction
cmp-final-size = Final size
cmp-actual-reduction = Actual reduction
cmp-estimate-unavailable = Unavailable (variable bitrate / CRF)
cmp-estimate-target = ~{ $size } (target)
cmp-saved = { $size } saved
cmp-larger = { $size } larger
cmp-pending-final = Pending
cmp-state-pending = Ready
cmp-state-queued = Queued
cmp-state-compressing = Compressing
cmp-state-completed = Completed
cmp-state-failed = Failed
cmp-state-cancelled = Cancelled
cmp-fallback-sw = Software fallback
cmp-ffmpeg-unavailable = FFmpeg was not found. Install FFmpeg or configure its path in Settings.
cmp-notif-completed = Compression completed
cmp-notif-failed = Compression failed
cmp-empty-title = No files in compressor queue
cmp-file-picker-title = Select media files to compress
cmp-elapsed = { $time } elapsed
cmp-eta = ETA { $time }

state-deleted = Deleted
tip-deleted-file = This file no longer exists on disk.
state-unavailable = Unavailable
ctx-remove-from-list = Remove from list
ctx-add-favorite = Add to favorites
ctx-remove-favorite = Remove from favorites
tip-favorited = Favorited
ctx-copy-original-url = Copy original URL

# Auto Updater
settings-section-updates = Updates
pref-auto-check-updates = Automatically check for updates
pref-auto-check-updates-info = Check for new ClipX releases in the background.
pref-auto-download-updates = Automatically download updates
pref-auto-download-updates-info = Download available updates silently in the background.
pref-auto-install-updates = Install updates automatically
pref-auto-install-updates-info = Apply prepared updates when ClipX is closed.
pref-release-channel = Release channel
pref-release-channel-stable = Stable
pref-check-app-updates = Check for updates
pref-check-updates-info = Query official ClipX releases now.
pref-check-updates-btn = Check now
pref-check-updates-download-btn = Download update
pref-check-updates-restart-btn = Restart to update
pref-check-updates-checking = Checking…
pref-check-updates-up-to-date = ClipX is up to date.
pref-current-version = Current version
pref-last-checked = Last checked
pref-last-checked-never = Never

statusbar-update-checking = Checking for updates...
statusbar-update-downloading = Downloading update...
statusbar-update-downloading-pct = Downloading update · { $pct }%
statusbar-update-verifying = Verifying update...
statusbar-update-ready = Restart to update
statusbar-update-installing = Installing update...
statusbar-update-available = Update available · { $version }
statusbar-update-failed = Update failed
statusbar-update-ready-tooltip = Restart ClipX to apply { $version }
statusbar-update-blocked = Finish { $count } active operation(s) before restarting to update.
update-inline-downloading = Downloading { $version } · { $progress } ({ $speed })
update-inline-verifying = Verifying integrity and provenance of { $version }…
update-inline-ready = { $version } is verified and ready. It will be applied when ClipX closes.
update-inline-ready-manual = { $version } is verified and ready. Restart ClipX to apply it.
update-inline-available = Version { $version } is available ({ $size }).
update-inline-bg-check-off = Automatic checking is disabled. You can still check manually.

update-dialog-title = Update available
update-dialog-current = Current version
update-dialog-new = New version
update-dialog-size = Download size
update-dialog-size-unknown = Unknown
update-dialog-view-notes = View release notes
update-dialog-later = Later
update-dialog-download-install = Download & install
update-dialog-install-now = Install & restart
update-dialog-defer = Install later
update-dialog-retry = Retry
update-dialog-close = Close
update-dialog-cancel = Cancel
update-dialog-open-release = Open release page
update-dialog-downloading = Downloading update…
update-dialog-verifying = Verifying integrity and provenance…
update-dialog-ready = Update verified and ready to install.
update-dialog-installing = Launching update…
update-dialog-cancelled = Update download cancelled.
update-dialog-failed = Update failed
update-dialog-rate-limit = GitHub API rate limit reached. Please try again later.
update-dialog-dev-build = Automatic installation is unavailable in development builds. Open the official release page to download it manually.
update-dialog-not-writable = The AppImage directory is not writable. Open the official release page to download the update manually.
update-dialog-active-ops-title = Active operations in progress
update-dialog-active-ops-desc = { $count } operation(s) are currently running. Finishing them before restarting prevents interruptions.
update-notif-available-title = ClipX update available
update-notif-available-body = Version { $version } is ready to download.
update-notif-ready-title = ClipX update ready
update-notif-ready-body = Version { $version } has been verified and is ready to install.

# Batch Download
batch-title = Batch download
batch-step-links = Links
batch-step-configure = Configure
batch-step-review = Review
batch-links-label = Media URLs (one per line)
batch-links-placeholder = Paste one or more URLs, one per line…
batch-btn-paste = Paste
batch-btn-clear = Clear
batch-count-valid = { $count } valid
batch-count-invalid = { $count } invalid
batch-count-duplicate = { $count } duplicate
batch-count-truncated = { $count } skipped (limit { $max })
batch-btn-continue = Continue
batch-btn-download-all = Download all
batch-inspecting-progress = Fetching metadata ({ $done } / { $total })…
batch-inspect-done = Metadata ready ({ $ready } / { $total })
batch-mode-global = Global settings
batch-mode-individual = Individual settings
batch-section-media-list = Media items
batch-item-loading = Fetching metadata…
batch-item-ready = Ready
batch-item-failed = Failed
batch-item-retry = Retry
batch-item-remove = Remove
batch-item-customized = Custom
batch-item-reset = Reset to global
batch-item-playlist-dup = Already in batch
batch-item-playlist-select = Select items
batch-item-playlist-all = Entire playlist
batch-field-type = Media type
batch-field-format = Output format
batch-field-quality = Quality
batch-field-fps = Frame rate
batch-field-audio-quality = Audio quality
batch-field-subtitles = Subtitles
batch-field-priority = Priority
batch-type-video = Video
batch-type-audio = Audio
batch-fps-auto = Auto
batch-quality-best = Best available
batch-review-items = Selected media
batch-review-playlists = Playlists
batch-review-errors = Unavailable / failed
batch-review-destination = Destination
batch-review-priority = Priority
batch-review-estimated-size = Estimated size
batch-review-approx = ~{ $size } (approx.)
batch-review-unknown = Unknown
batch-review-mode-mixed = Global + { $count } custom
batch-review-mode-global = Global settings
batch-review-skipped-hint = Failed or empty items will be skipped.
batch-added-msg = { $count } download(s) added to Downloads.
notif-batch-summary-title = Batch download finished
notif-batch-summary-body = { $completed } completed · { $failed } failed · { $cancelled } cancelled

# Temporary Auto Updater Preview (debug builds only)
pref-preview-update-dialog = Preview update dialog
pref-preview-update-dialog-info = Development preview only: opens the real update dialog with simulated data (no network calls).
update-preview-badge = Preview mode (simulated data — no network or installation)

# Unified Download Window
dl-mode-smart = Smart
dl-mode-custom = Custom
dl-mode-batch = Batch
dl-url-placeholder = Paste a media URL...
dl-url-invalid = Enter a valid HTTP or HTTPS URL.
dl-url-duplicate = This URL is already queued or downloading.
dl-mode-smart-desc = Uses your default download preferences to fetch metadata and start the download right away.
dl-mode-custom-desc = Fetch metadata first, then choose format, quality, subtitles, filename, and destination.
dl-mode-batch-desc = Paste one URL per line to fetch metadata concurrently and configure downloads together or individually.
dl-batch-preserved = { $count } URLs preserved in Batch mode
dl-clipboard-unavailable = No valid HTTP or HTTPS URL was found in the clipboard.
dl-smart-playlist-fallback = Smart download is unavailable for playlists — switched to Custom.
dl-btn-clear = Clear
dl-btn-paste = Paste
dl-quick-smart-tip = Quick smart download from clipboard
dl-new-download-tip = New download
dl-loading-title = Preparing your download
dl-loading-desc-smart = Analyzing the link so ClipX can pick the best match using your default preferences.
dl-loading-desc-custom = Analyzing the link so you can choose format, quality, subtitles, and destination.
dl-loading-desc-batch = Fetching metadata for each link before configuring your batch downloads.
dl-loading-footer-active = Fetching media details…
dl-loading-footer-failed = Could not prepare this download.
dl-loading-retry = Retry

# Smart Download Profiles & Management
settings-sub-downloads-general = General
settings-sub-smart-download = Smart Download
profile-section-profiles = Download profiles
profile-section-media = Media settings
profile-section-metadata = Metadata & post-processing
profile-section-file = File & destination
profile-section-behavior = Download behavior
profile-active = Active profile
profile-active-desc = Default profile used by Smart Download across ClipX.
profile-manage = Manage profiles
profile-manage-desc = Create, edit, duplicate, rename, or reset download profiles.
profile-window-title = Download profiles
profile-new = New profile
profile-set-active = Set as active
profile-rename = Rename
profile-duplicate = Duplicate
profile-reset-defaults = Reset to defaults
profile-delete = Delete
profile-builtin-badge = Built-in
profile-restore-all = Restore defaults
profile-media-type = Media type
profile-media-video = Video
profile-media-audio = Audio
profile-output-format = Output format
profile-format-auto = Automatic
profile-max-resolution = Maximum resolution
profile-resolution-original = Original
profile-fps = Frame rate
profile-fps-original = Original
profile-video-codec = Video codec
profile-audio-codec = Audio codec
profile-audio-bitrate = Audio bitrate
profile-bitrate-best = Best available
profile-audio-quality = Audio quality
profile-embed-metadata = Embed metadata
profile-embed-thumbnail = Embed thumbnail
profile-embed-chapters = Embed chapters
profile-download-subs = Download subtitles
profile-embed-subs = Embed subtitles
profile-sub-lang = Subtitle language
profile-use-default-folder = Use default downloads folder
profile-custom-folder = Profile folder
profile-organize-by-type = Organize downloads by type
profile-filename-template = Filename template
profile-filename-template-desc = Supports { $vars }.
profile-duplicate-behavior = Duplicate files
profile-dup-skip = Skip existing
profile-dup-keep = Keep both
profile-dup-replace = Replace existing
profile-priority = Download priority
profile-quality-fallback = When requested quality is unavailable
profile-fallback-best = Best available within profile limits
profile-fallback-ask = Ask before downloading
profile-fallback-cancel = Cancel download
profile-playlist-behavior = When receiving a playlist
profile-playlist-custom = Open in Custom download
profile-playlist-all = Download entire playlist
profile-playlist-cancel = Cancel download
profile-lossless-note = FLAC and high bitrates preserve or re-encode the available source and cannot improve original source quality.
profile-summary-format = Format
profile-summary-quality = Quality
profile-summary-audio = Audio
profile-summary-bitrate = Bitrate
profile-summary-metadata = Metadata
profile-summary-meta-on = Embedded
profile-summary-meta-off = None
dl-profile-section = Download profile
dl-profile-smart-note = Download automatically using the selected profile.
update-dialog-subtitle = ClipX { $version }
update-dialog-ready-desc = A new version of ClipX is ready to install.
update-preview-pill = Preview mode · simulated data
storage-available = available
storage-used = Used
storage-free = Free
storage-total = Total
storage-open-folder = Open folder
storage-refresh = Refresh
storage-refreshing = Checking storage…
storage-badge-global = Global default
storage-used-by = Used by: { $profiles }
storage-volume-disconnected = Volume disconnected or unavailable
storage-volume-unavailable = Could not query storage information
storage-read-only = Read-only
storage-usage-videos = Videos
storage-usage-audio = Audio
storage-usage-playlists = Playlists
storage-usage-other = Other
storage-usage-cache = Cache
storage-usage-temp = Temporary files
storage-usage-total = Total storage usage
storage-usage-note = Counts only files tracked by ClipX, excluding personal files in shared folders.
storage-low-space-warn = Low disk space
storage-critical-space-warn = Critical disk space
profile-save-to = Save to
profile-save-default = Default download folder
profile-save-custom = Custom folder
profile-organize-inherit = Inherit global setting
profile-organize-enabled = Enabled
profile-organize-disabled = Disabled
profile-dest-empty = Choose a custom folder
profile-dest-disconnected = Volume is disconnected or unavailable
profile-dest-not-writable = Folder is not writable
profile-dest-invalid = Invalid folder path
dl-dest-error-empty-custom = This profile requires a valid custom folder. Update it in Profiles or Settings before downloading.
dl-dest-error-unavailable = Destination folder is unavailable or not writable: { $path }
dl-smart-destination = Destination

# Per-operation destination (New Download: Smart, Custom, Batch)
dest-mode-profile = Profile default
dest-mode-custom = Custom folder
tip-dest-restore = Restore profile default

# Local media intake validation
media-input-rejected-image = “{ $file }” is an image. ClipX only accepts video and audio files.
media-input-rejected-unsupported = “{ $file }” is not a supported video or audio format.
media-input-rejected-many = { $count ->
    [one] { $count } file was skipped
   *[other] { $count } files were skipped
} — ClipX only accepts video and audio files.
media-picker-filter = Video and audio

settings-sub-layout = Layout
pref-navigation-layout = Navigation layout
pref-navigation-layout-info = Sidebar on the left, or a toolbar below the title bar.
layout-vertical = Vertical
layout-horizontal = Horizontal
pref-show-menu-bar = Show menu bar
pref-show-menu-bar-info = File, Edit, View, Tools and Help menus in the title bar. F10 opens it.
menu-file = File
menu-edit = Edit
menu-view = View
menu-tools = Tools
menu-help = Help
menu-open = Menu
menu-exit = Exit
menu-rename = Rename
menu-copy-url = Copy URL
menu-select-all = Select All
menu-remove = Remove
menu-properties = Properties
menu-find = Find
menu-preferences = Preferences…
menu-show-sidebar = Expanded sidebar
menu-show-status-bar = Status bar
menu-font-larger = Increase font size
menu-font-smaller = Decrease font size
menu-font-reset = Reset font size
menu-website = Website
menu-report-issue = Report an Issue
menu-check-updates = Check for Updates
menu-about = About ClipX
menu-diagnostics = Diagnostics
update-dialog-title-check = Software update
update-dialog-check-failed = Could not check for updates. Verify your connection.
tool-section-format = Format
tool-section-video = Video
tool-section-audio = Audio
tool-section-image = Image
tool-section-compression = Compression
tool-section-estimate = Size estimate
tool-advanced = Advanced settings
tool-settings = Settings
tool-drop-compact = Drop more files here
tool-files-count = { $count ->
    [one] { $count } file
   *[other] { $count } files
}
tool-status-running = { $count } in progress
tool-status-done = { $count } completed
tool-status-failed = { $count } failed
action-select-profile = Select Profile

## Trimmer
nav-trimmer = Trimmer
ctx-trim-media = Trim media
settings-tools-trimmer-enabled = Trimmer
settings-tools-trimmer-enabled-desc = Show the video and audio trimming tool.
media-open = Open Media
trim-close = Close media
trim-no-media = No media open
trim-empty-title = Open a video or audio file
trim-empty-hint = Choose it with Open Media, drop it here, or use “Trim media” on a download.
trim-loading = Reading media…
trim-analyzing = Analyzing audio…
trim-open-failed = This file could not be opened
trim-audio-unavailable = Audio output is unavailable: the preview is silent. Exports keep their audio.
trim-play = Play (Space)
trim-pause = Pause (Space)
trim-back = Back 5 seconds
trim-forward = Forward 5 seconds
trim-prev-frame = Previous frame (←)
trim-next-frame = Next frame (→)
trim-set-start = Set start at playhead (I)
trim-set-end = Set end at playhead (O)
trim-play-selection = Play selection (P)
trim-mute = Mute (M)
trim-zoom-in = Zoom in (+, Ctrl+scroll)
trim-zoom-out = Zoom out (−)
trim-fit = Fit timeline (0)
trim-start = Start
trim-end = End
trim-duration = Duration
trim-reset = Select all (R)
trim-accurate = Accurate Trim
trim-lossless = Lossless Trim
trim-accurate-note = Exact cut points. The media is re-encoded, keeping the source codecs when an encoder is available.
trim-lossless-note = No re-encoding. The start snaps to the previous keyframe and some formats may cut slightly off.
trim-keyframe-note = No re-encoding. The output will start at { $time }, { $delta } s before your mark.
trim-name-placeholder = File name (optional)
trim-export = Export
trim-notif-done = Trim finished
trim-notif-failed = Trim failed
media-from-computer = From computer…
media-from-library = From library
media-library-empty = No downloaded media
trim-export-settings = Export Settings
trim-method = Trim method
trim-file-name = Output file name
trim-destination = Destination folder

# API
settings-cat-api = API
pref-api-enabled = Enable the API server
pref-api-enabled-info = Lets programs on this computer talk to ClipX over HTTP. It is never reachable from the network.
pref-api-port = Port
pref-api-port-info = A number from 1024 to 65535. Applied when you press Enter or leave the field.
pref-api-status = Status
api-status-disabled = Off
api-status-starting = Starting…
api-status-running = Running
api-status-port-in-use = Not running: port { $port } is already in use
api-status-failed = Not running: { $error }
pref-api-token = Access token
pref-api-token-info = Send it as a Bearer token. Regenerating it disconnects programs that use the old one.
api-token-copy = Copy
api-token-regenerate = Regenerate
api-token-copied = Token copied
api-token-regenerated = A new token is in use
api-token-error = Could not access the token: { $error }
pref-api-folders = Authorized folders
pref-api-folders-info = The API may convert, compress and trim files from these folders, besides the download and output folders of ClipX.
api-section-server = Server
api-section-access = Access
api-section-media = Media
api-folders-empty = No folders added
api-folders-add = Add folder
api-folders-remove = Remove
api-folders-refused = A whole drive cannot be authorized; choose a folder
pref-api-swagger = API documentation
pref-api-swagger-info = Opens Swagger UI in your browser while the server is running.
api-swagger-open = Open Swagger UI
api-trims-title = API trims
api-trim-queued = Queued
api-trim-running = Trimming
api-trim-completed = Completed
api-trim-failed = Failed
api-trim-cancelled = Cancelled
api-trim-cancel = Cancel
api-trim-dismiss = Dismiss

# Clippy
assistant-toggle = Clippy
assistant-new = New conversation
assistant-history = History
assistant-settings = Chat settings
assistant-close = Close
assistant-chat = Chat
assistant-greeting = Hi! How can I help?
assistant-intro = Ask about your downloads and media, or start with a suggestion.
assistant-suggest-download = Download a video from a link
assistant-suggest-convert = Convert a file to MP4
assistant-suggest-recent = What did I download recently?
assistant-suggest-organize = How can I organize my downloads?
assistant-placeholder = Ask Clippy…
assistant-attach-remove = Remove attachment
assistant-send =  Send
assistant-thinking = Thinking
assistant-setting-model = Model
assistant-setting-provider = Provider
assistant-setting-none = Not connected yet
settings-cat-clippy = Clippy
clippy-section-assistant = Assistant
clippy-section-provider = Provider
clippy-section-replies = Replies
pref-clippy-enabled = Enable Clippy
pref-clippy-enabled-info = Shows the assistant button and panel
pref-clippy-confirm = Confirm actions
pref-clippy-confirm-info = Ask before an operation that changes data or files
pref-clippy-provider = Provider
pref-clippy-provider-info = The service that answers
pref-clippy-base-url = Base URL
pref-clippy-base-url-info = Address of the server
pref-clippy-api-key = API key
pref-clippy-api-key-info = Kept in the system credential store, never in the settings file
pref-clippy-model = Model
pref-clippy-model-info = Type an identifier or pick one from the list
pref-clippy-test = Test connection
pref-clippy-test-info = Checks the address, the key and the model without generating anything
pref-clippy-temperature = Temperature
pref-clippy-temperature-info = Higher is more creative. Empty uses the provider's default
pref-clippy-max-tokens = Max output tokens
pref-clippy-max-tokens-info = Limit for each reply. Empty uses the provider's default
pref-clippy-instructions = System instructions
pref-clippy-instructions-info = Additional guidance for every conversation
clippy-provider-choose = Choose…
clippy-url-required = Enter the server's address, such as http://localhost:1234/v1
clippy-url-used = Requests go to { $url }
clippy-key-checking = Checking…
clippy-key-stored = Saved
clippy-key-save = Save
clippy-key-cancel = Cancel
clippy-key-show = Show
clippy-key-hide = Hide
clippy-key-replace = Replace
clippy-key-remove = Remove
clippy-model-refresh = Refresh list
clippy-model-loading = Loading models…
clippy-model-none = The provider listed no models. Type the identifier above.
clippy-model-no-match = No model matches
clippy-test-button = Test
clippy-test-running = Testing…
clippy-test-ok = Connected. The model is available.
clippy-error-store = The system credential store is not available or is locked
clippy-error-store-failed = The system credential store refused the operation
clippy-error-missing-key = Save an API key first
clippy-error-invalid-key = The API key has invalid characters
clippy-error-invalid-url = The base URL is not valid
clippy-error-insecure-url = A key is only sent over HTTPS or to this computer
clippy-error-invalid-model = Enter a valid model identifier
clippy-error-unreachable = Could not reach the server
clippy-error-timeout = The server did not answer in time
clippy-error-unauthorized = The API key was not accepted
clippy-error-forbidden = Access was denied for this key
clippy-error-model = This model is not available
clippy-error-not-found = No API was found at this address
clippy-error-rate-limit = Rate limit reached. Try again later.
clippy-error-rate-limit-wait = Rate limit reached. Try again in { $seconds } s.
clippy-error-status = The server returned error { $status }
clippy-error-response = The server's answer was not understood
assistant-setup-title = Set up Clippy
assistant-setup-body = Choose a provider and a model to get started.
assistant-open-settings = Open Settings
assistant-model-none = No model
assistant-model-manage = Manage in Settings…
assistant-attach = Attach video or audio
assistant-stop = Stop
assistant-stopping = Stopping…
assistant-retry = Try again
assistant-jump = Jump to the latest
assistant-history-delete = Delete conversation
assistant-history-search = Search conversations
assistant-history-today = Today
assistant-history-yesterday = Yesterday
assistant-history-week = Previous 7 days
assistant-history-older = Older
assistant-history-empty = No conversations yet
assistant-history-empty-hint = What you ask Clippy is kept here.
assistant-history-no-match = Nothing found
assistant-history-no-match-hint = Try other words.
assistant-delete-title = Delete conversation?
assistant-delete-body = “{ $title }” will be permanently deleted.
assistant-delete-confirm = Delete
assistant-group-model = Active model
assistant-group-conversation = This conversation
assistant-group-context = Context usage
assistant-style = Response style
assistant-style-concise = Concise
assistant-style-balanced = Balanced
assistant-style-detailed = Detailed
assistant-language = Response language
assistant-language-auto = Automatic
assistant-temporary = Temporary chat
assistant-temporary-hint = Not saved to the history.
assistant-temporary-started = Choose it before the first message.
assistant-tools = Allow tools
assistant-tools-hint = Lets Clippy act on downloads and media.
assistant-confirm = Confirm actions
assistant-confirm-hint = Ask before every change in this conversation.
assistant-confirm-global = Already required by your global settings.
assistant-context-used = { $used } of { $window } tokens ({ $percent }%)
assistant-context-tokens = { $used } tokens. The model does not report its window size.
assistant-context-unknown = Appears after a reply, when the provider reports it.
assistant-restore = Restore defaults
assistant-question-multiple = Choose as many as apply.
assistant-question-own = Or answer in your own words
assistant-question-confirm = Confirm
assistant-question-dismiss = Dismiss
assistant-question-unanswered = Not answered
assistant-tool-list-profiles = Reading the download profiles
assistant-tool-get-profile = Checking a download profile
assistant-tool-set-favorite = Updating favorites
assistant-ask-set-favorite = Change your favorites?
assistant-op-missing = Completed · file no longer found
assistant-op-unknown = Outcome unknown: ClipX closed before it was seen
assistant-op-untitled = Untitled
assistant-op-locate = Locate in library
assistant-confirm-repeated = This was already done earlier in this conversation.
assistant-edit = Edit message
assistant-edit-send = Send again
assistant-message-delete = Delete message
assistant-message-delete-title = Delete this message?
assistant-message-delete-body = It and everything after it in this conversation will be removed. Downloads, operations and files stay as they are.
assistant-hint-download = Download a video as MP3…
assistant-hint-convert = Convert my last download to MP4…
assistant-hint-profile = Which download profiles do I have?
assistant-hint-trim = Trim the first 30 seconds of a video…
assistant-hint-recent = What did I download recently?
assistant-event-done = { $title } finished
assistant-event-failed = { $title } failed
assistant-event-cancelled = { $title } was cancelled
assistant-event-interrupted = { $title } was interrupted
assistant-clipping = Clipping
assistant-processing = Processing
assistant-working = Working on it
assistant-connecting = Connecting the dots
assistant-tool-update-plan = Updating the plan
assistant-plan = Plan
assistant-history-rename = Rename conversation
assistant-command-download = Download from an address
assistant-command-convert = Convert a file
assistant-command-compress = Make a file smaller
assistant-command-trim = Save part of a file
assistant-command-search = Search the library
assistant-command-favorites = Show favorites
assistant-command-help = What Clippy can do
assistant-pop-out = Open in a separate window
assistant-dock = Return to the main window
assistant-op-attempt = Attempt { $count }
assistant-tool-create-profile = Create profile
assistant-tool-update-profile = Change profile
assistant-tool-select-profile = Select profile
assistant-tool-delete-profile = Delete profile
assistant-ask-create-profile = Create this profile?
assistant-ask-update-profile = Overwrite this profile's settings?
assistant-ask-select-profile = Make this the active profile?
assistant-ask-delete-profile = Delete this profile?
clippy-temperature-example = e.g. 0.7
clippy-max-tokens-example = e.g. 4096
clippy-instructions-example = e.g. Answer concisely and prefer MP4 downloads.
assistant-sidebar-show = Show conversations
assistant-sidebar-hide = Hide conversations
pref-clippy-separate-window = Always open in a separate window
pref-clippy-separate-window-info = Opening Clippy shows its own window instead of the sidebar
assistant-history-pin = Pin
assistant-history-unpin = Unpin
assistant-history-pinned = Pinned
assistant-history-more = Conversation options
assistant-failed-auth = Authentication failed
assistant-failed-rate = Rate limit reached
assistant-failed-connection = Connection problem
assistant-failed-model = Model not compatible
assistant-failed-context = Conversation too long
assistant-failed-request = Invalid request
assistant-failed-details = Technical details
assistant-failed-copy = Copy details
assistant-tool-remove-from-library = Removing from the library
assistant-tool-delete-media-files = Deleting files
assistant-ask-remove-from-library = Remove from the library?
assistant-ask-delete-media-files = Delete these files?
assistant-removal-keeps = The files stay on your computer. Only ClipX forgets them.
assistant-removal-deletes = The files are moved to the system trash and leave the library.
assistant-removal-total = Media: { $items } · Files: { $files } · { $size }
assistant-removal-no-file = No file on disk
assistant-removal-remove = Remove from library
assistant-removal-delete = Delete file
assistant-op-removed = Removed from the library
assistant-op-deleted = File deleted
assistant-failed-dismiss = Dismiss
assistant-confirm-allow = Allow
assistant-confirm-cancel = Cancel
assistant-notice-stopped = Stopped
assistant-notice-length = The reply reached the token limit
assistant-notice-refused = The model declined to answer this
assistant-notice-limit = Stopped after too many tool calls
assistant-tool-arguments = Arguments
assistant-tool-result = Result
assistant-tool-list-downloads = Reading the library
assistant-tool-get-download = Checking a download
assistant-tool-start-download = Starting a download
assistant-tool-wait-for-download = Waiting for the download
assistant-tool-wait-for-operation = Waiting for the operation
assistant-tool-cancel-download = Cancelling a download
assistant-tool-retry-download = Retrying a download
assistant-tool-list-operations = Listing operations
assistant-tool-get-operation = Checking an operation
assistant-tool-convert-media = Converting a file
assistant-tool-compress-media = Compressing a file
assistant-tool-trim-media = Trimming a file
assistant-tool-cancel-operation = Cancelling an operation
assistant-ask-start-download = Start this download?
assistant-ask-cancel-download = Cancel this download?
assistant-ask-retry-download = Retry this download?
assistant-ask-convert-media = Convert this file?
assistant-ask-compress-media = Compress this file?
assistant-ask-trim-media = Trim this file?
assistant-ask-cancel-operation = Cancel this operation?
assistant-op-queued = Queued
assistant-op-downloading = Downloading
assistant-op-processing = Processing
assistant-op-running = In progress
assistant-op-done = Completed
assistant-op-failed = Failed
assistant-op-cancelled = Cancelled
assistant-op-paused = Paused
clippy-error-context = This conversation is too long for the model. Start a new one.
clippy-error-tools = This model cannot use tools. Choose another one.
clippy-model-unverified = ClipX could not confirm that this model supports chat and tools.

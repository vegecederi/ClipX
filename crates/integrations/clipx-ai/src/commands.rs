//! Slash commands: shorthands the user types. They only tell the model what is meant; the
//! tools, their permissions and their confirmations stay as they are.

/// Name and what the model is told.
pub const COMMANDS: [(&str, &str); 7] = [
    (
        "download",
        "Use start_download for the address given; ask for it if missing.",
    ),
    (
        "convert",
        "Use convert_media; ask for the file or the target format if missing.",
    ),
    (
        "compress",
        "Use compress_media; ask for the file if missing.",
    ),
    (
        "trim",
        "Use trim_media; ask for the file, start or end if missing.",
    ),
    (
        "search",
        "Use list_downloads with the given words as the query.",
    ),
    (
        "favorites",
        "Use list_downloads with the favorites collection.",
    ),
    (
        "help",
        "Say briefly what you can do in ClipX and list the commands /download, /convert, \
         /compress, /trim, /search, /favorites and /help. Call no tool.",
    ),
];

/// The command a message starts with.
pub fn command(text: &str) -> Option<(&'static str, &'static str)> {
    let name = text.strip_prefix('/')?.split_whitespace().next()?;
    COMMANDS.into_iter().find(|(known, _)| *known == name)
}

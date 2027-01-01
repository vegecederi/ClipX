//! "Open media" menu shared by the Trimmer, Converter and Compressor: a file from the
//! computer, or one already downloaded into the ClipX library.

use crate::{
    AppController,
    design::{icon, rem_px},
};
use clipx_core::i18n;
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable,
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
use std::{collections::HashSet, path::PathBuf, rc::Rc};

const MAX_LIBRARY_ENTRIES: usize = 100;

/// Downloaded media still on disk, newest first, playlist items included.
fn library_files(cx: &App) -> Vec<(SharedString, PathBuf)> {
    let Some(controller) = cx.try_global::<AppController>() else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    controller
        .jobs
        .iter()
        .rev()
        .flat_map(|job| {
            let own = (job.state == clipx_core::State::Completed)
                .then_some((job.name.as_str(), &job.file));
            own.into_iter().chain(
                job.playlist_files
                    .iter()
                    .map(|item| (item.title.as_str(), &item.file)),
            )
        })
        .filter(|(_, file)| {
            clipx_media::is_supported_media_input(file) && seen.insert(*file) && file.is_file()
        })
        .take(MAX_LIBRARY_ENTRIES)
        .map(|(name, file)| {
            let label: String = name.chars().take(60).collect();
            (label.into(), file.clone())
        })
        .collect()
}

/// The "Open Media" button of every media tool, with its menu.
pub(crate) fn open_media_button(
    id: impl Into<ElementId>,
    disabled: bool,
    from_computer: impl Fn(&mut Window, &mut App) + 'static,
    from_library: impl Fn(PathBuf, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let from_computer = Rc::new(from_computer);
    let from_library = Rc::new(from_library);
    Button::new(id)
        .outline()
        .h(rem_px(30.))
        .px_3()
        .rounded_full()
        .disabled(disabled)
        .icon(icon("folder-open").size(px(14.)))
        .label(i18n::t("media-open"))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            let from_computer = from_computer.clone();
            let menu = menu.min_w(px(220.)).item(
                PopupMenuItem::new(i18n::t("media-from-computer"))
                    .icon(icon("folder"))
                    .on_click(move |_, w, cx| from_computer(w, cx)),
            );
            let files = library_files(cx);
            let from_library = from_library.clone();
            menu.submenu_with_icon(
                Some(icon("download")),
                i18n::t("media-from-library"),
                window,
                cx,
                move |mut sub, _, _| {
                    sub = sub.min_w(px(260.)).scrollable(true).max_h(px(360.));
                    if files.is_empty() {
                        return sub.item(
                            PopupMenuItem::new(i18n::t("media-library-empty")).disabled(true),
                        );
                    }
                    for (label, path) in &files {
                        let (pick, path) = (from_library.clone(), path.clone());
                        sub = sub.item(
                            PopupMenuItem::new(label.clone())
                                .on_click(move |_, w, cx| pick(path.clone(), w, cx)),
                        );
                    }
                    sub
                },
            )
        })
        .into_any_element()
}

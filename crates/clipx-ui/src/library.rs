use super::*;
use gpui_component::WindowExt;
pub fn time(sec: u64) -> String {
    format!("{}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
}
fn speed(v: f64) -> String {
    let v = v.abs();
    if v >= 1048576. {
        format!("{:.1} MiB/s", v / 1048576.)
    } else {
        format!("{:.0} KiB/s", v / 1024.)
    }
}
#[derive(Default)]
pub struct Speed(pub HashMap<i64, f64>);
impl Render for Speed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(speed(self.0.values().sum::<f64>().max(0.0)))
    }
}
#[derive(Default)]
pub struct Meter(pub Progress);
impl Render for Meter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(!Theme::global(cx).is_dark());
        let v = self.0;
        let fill = div()
            .h_full()
            .bg(p.accent)
            .with_spring(
                "progress",
                spring(v.fraction, cx.reduce_motion()),
                |d, t| d.w(relative(t.clamp(0., 1.))),
            )
            .into_any_element();
        col()
            .gap_1()
            .child(caption(
                format!(
                    "{:.1}%   ·   {}   {}",
                    v.fraction * 100.,
                    speed(v.speed),
                    v.eta
                        .map(|n| format!("·   {} left", time(n)))
                        .unwrap_or_default()
                ),
                p,
            ))
            .child(div().h(px(3.)).rounded(px(2.)).bg(p.line).child(fill))
    }
}
pub fn thumbnail(path: &std::path::Path, width: f32, height: f32, p: Palette) -> Div {
    row()
        .justify_center()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(5.))
        .overflow_hidden()
        .bg(p.hover)
        .text_color(p.dim)
        .when_else(
            path.as_os_str().is_empty(),
            |d| d.child(icon("film")),
            |d| {
                d.child(
                    img(path.to_owned())
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
            },
        )
}
impl Screen {
    pub fn visible(&self, cx: &App) -> Vec<usize> {
        let query = if self.searching {
            self.search.read(cx).value().to_lowercase()
        } else {
            String::new()
        };
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| {
                let page = match self.page {
                    0 => true,
                    1 => matches!(j.state, State::Queued | State::Paused | State::Interrupted),
                    2 => j.state == State::Completed,
                    3 => matches!(j.state, State::Completed | State::Failed | State::Cancelled),
                    _ => false,
                };
                page && match self.filter {
                    1 => !j.format.audio,
                    2 => j.format.audio,
                    3 => j.state == State::Failed,
                    _ => true,
                } && (query.is_empty() || j.name.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        let indices = self.visible(cx);
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|&i| self.selected.contains(&self.jobs[i].id));
        let index = current
            .map(|i| {
                if forward {
                    (i + 1).min(indices.len() - 1)
                } else {
                    i.saturating_sub(1)
                }
            })
            .unwrap_or_default();
        self.selected = HashSet::from([self.jobs[indices[index]].id]);
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify()
    }
    pub fn copy(&self, cx: &mut App) {
        let urls = self
            .jobs
            .iter()
            .filter(|j| self.selected.contains(&j.id))
            .map(|j| j.url.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !urls.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(urls))
        }
    }
    pub fn remove(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        let ids = self.selected.clone();
        let tx = self.tx.clone();
        w.open_dialog(cx, move |dialog, _, _| {
            let ids = ids.clone();
            let tx = tx.clone();
            let confirm = move || {
                for id in &ids {
                    let _ = tx.try_send(Request::Remove(*id));
                }
            };
            let enter = confirm.clone();
            dialog
                .centered()
                .w(px(385.))
                .title("Remove from library?")
                .child("Active downloads will stop. Files already on disk will be kept.")
                .on_ok(move |_, _, _| {
                    enter();
                    true
                })
                .footer(
                    row()
                        .justify_end()
                        .child(
                            Button::new("cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(Button::new("delete").danger().label("Remove").on_click(
                            move |_, w, cx| {
                                confirm();
                                w.close_dialog(cx)
                            },
                        )),
                )
        });
    }
    pub fn edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.len() != 1 {
            return;
        }
        if let Some(j) = self
            .jobs
            .iter()
            .find(|j| self.selected.contains(&j.id) && !j.state.running())
        {
            self.editing = Some(j.id);
            set(&self.rename, j.name.clone(), w, cx);
            focus(&self.rename, w, cx);
            cx.notify()
        }
    }
    fn item(&self, j: &Job, p: Palette, cx: &Context<Self>) -> AnyElement {
        let id = j.id;
        let selected = self.selected.contains(&id);
        let done = j.state == State::Completed;
        let failed = j.state == State::Failed;
        let editing = self.editing == Some(id);
        let stopped = j.state.retryable();
        let file = j.file.clone();
        let folder = j.folder.clone();
        let mut info = col().flex_1().gap(px(3.));
        if editing {
            info = info.child(Input::new(&self.rename).small())
        } else {
            info = info.child(
                div()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(j.name.clone()),
            )
        }
        info = info.child(
            row()
                .child(caption(
                    format!("{}  ·  {}", j.output.to_uppercase(), j.format.quality),
                    p,
                ))
                .child(caption(format!("{:?}", j.state), p).text_color(if done {
                    p.ok
                } else if failed {
                    p.bad
                } else {
                    p.dim
                })),
        );
        if j.state == State::Downloading {
            info = info.child(self.meters[&id].clone())
        }
        if failed {
            info = info.child(caption(j.error.clone(), p).text_color(p.bad))
        }
        let weak = cx.weak_entity();
        let can_rename = !j.state.running();
        let url = j.url.clone();
        let handle = self.focus.clone();
        let error = j.error.clone();
        let mut line = row()
            .id(("job", id as usize))
            .h(px(90.))
            .w_full()
            .gap_3()
            .border_b_1()
            .border_color(p.line)
            .px_3()
            .when(selected, |d| d.bg(p.selected))
            .when(!selected, |d| d.hover(|d| d.bg(p.hover)))
            .when(!editing, |d| {
                d.on_click(cx.listener(move |s, _, w, cx| {
                    s.selected = HashSet::from([id]);
                    w.focus(&s.focus, cx);
                    cx.notify()
                }))
            })
            .child(thumbnail(&j.thumbnail, 94., 54., p))
            .child(info);
        if done {
            line = line
                .child(
                    tool("open", "play", "Open file")
                        .on_click(move |_, _, _| clipx_platform::open(file.clone())),
                )
                .child(
                    tool("folder", "folder-open", "Open destination")
                        .on_click(move |_, _, _| clipx_platform::open(folder.clone())),
                )
        } else {
            if failed {
                line = line.child(tool("details", "info", "View error").on_click(cx.listener(
                    move |s, _, _, cx| {
                        s.error = error.clone();
                        cx.notify()
                    },
                )))
            }
            line = line.child(
                tool(
                    "pause",
                    if stopped { "play" } else { "pause" },
                    if stopped {
                        "Resume / retry"
                    } else {
                        "Pause download"
                    },
                )
                .on_click(cx.listener(move |s, _, _, _| {
                    s.send(if stopped {
                        Request::Resume(id)
                    } else {
                        Request::Pause(id)
                    })
                })),
            )
        }
        if j.state.running() || j.state == State::Queued {
            line = line.child(
                tool("cancel-job", "circle-stop", "Cancel download")
                    .on_click(cx.listener(move |s, _, _, _| s.send(Request::Cancel(id)))),
            );
        }
        line.child(
            tool("remove", "trash", "Remove from library").on_click(cx.listener(
                move |s, _, w, cx| {
                    s.selected = HashSet::from([id]);
                    s.remove(w, cx)
                },
            )),
        )
        .context_menu(move |menu, _, _| {
            let url = url.clone();
            let edit = weak.clone();
            let remove = weak.clone();
            menu.action_context(handle.clone())
                .item(
                    PopupMenuItem::new("Copy URL     Ctrl+C")
                        .icon(icon("copy"))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
                        }),
                )
                .when(can_rename, |m| {
                    m.item(
                        PopupMenuItem::new("Rename     F2")
                            .icon(icon("pencil"))
                            .on_click(move |_, w, cx| {
                                let _ = edit.update(cx, |s, cx| {
                                    s.selected = HashSet::from([id]);
                                    s.edit(w, cx)
                                });
                            }),
                    )
                })
                .separator()
                .item(
                    PopupMenuItem::new("Remove     Del")
                        .icon(icon("trash"))
                        .on_click(move |_, w, cx| {
                            let _ = remove.update(cx, |s, cx| {
                                s.selected = HashSet::from([id]);
                                s.remove(w, cx)
                            });
                        }),
                )
        })
        .into_any_element()
    }
    pub fn list(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let indices = self.visible(cx);
        if indices.is_empty() {
            let (title, hint) = if self.searching || self.filter != 0 {
                ("No matches", "Try a different search or filter.")
            } else {
                match self.page {
                    0 => (
                        "No downloads yet",
                        "Paste a link above or press Ctrl+N to get started.",
                    ),
                    1 => (
                        "Queue is empty",
                        "Waiting and paused downloads appear here.",
                    ),
                    2 => ("No completed downloads", "Finished files will appear here."),
                    _ => (
                        "No history yet",
                        "Completed and failed downloads appear here.",
                    ),
                }
            };
            return col()
                .flex_1()
                .justify_center()
                .items_center()
                .gap_2()
                .pb(px(55.))
                .child(
                    row()
                        .size(px(48.))
                        .justify_center()
                        .rounded(px(10.))
                        .bg(p.hover)
                        .text_color(p.dim)
                        .mb_1()
                        .child(icon("arrow-down-to-line").large()),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .child(title),
                )
                .child(caption(hint, p))
                .into_any_element();
        }
        let entity = cx.entity();
        uniform_list("library", indices.len(), move |range, _, cx| {
            entity.update(cx, |s, cx| {
                range
                    .map(|i| s.item(&s.jobs[indices[i]], p, cx))
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&self.scroll)
        .flex_1()
        .size_full()
        .into_any_element()
    }
}

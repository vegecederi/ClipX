use super::*;
fn choices(
    id: &'static str,
    label: String,
    options: Vec<String>,
    cx: &Context<Screen>,
    apply: impl Fn(&mut Screen, usize, &mut Window, &mut Context<Screen>) + 'static,
) -> AnyElement {
    let weak = cx.weak_entity();
    let apply = std::rc::Rc::new(apply);
    Button::new(id)
        .small()
        .outline()
        .label(label.clone())
        .icon(icon("chevron-down"))
        .dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true).max_h(px(270.));
            for (i, item) in options.iter().enumerate() {
                let weak = weak.clone();
                let apply = apply.clone();
                menu = menu.item(
                    PopupMenuItem::new(item.clone())
                        .checked(item == &label)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                apply(s, i, w, cx);
                                cx.notify()
                            });
                        }),
                );
            }
            menu
        })
        .into_any_element()
}
fn line(label: &'static str, control: impl IntoElement, p: Palette) -> Div {
    row()
        .min_h(px(35.))
        .justify_between()
        .child(caption(label, p).flex_shrink_0())
        .child(control)
}
fn output_options(f: &Format) -> Vec<String> {
    if f.audio {
        ["mp3", "m4a", "opus", "flac", "wav", "best"]
            .map(String::from)
            .to_vec()
    } else {
        let mut v = vec![f.ext.clone()];
        if f.ext != "mkv" {
            v.push("mkv".into())
        }
        v
    }
}
impl Screen {
    pub fn choose_default(&mut self, audio: bool) {
        let Some(m) = self.media.as_ref() else { return };
        let cap = self.prefs.quality;
        self.format = m
            .formats
            .iter()
            .enumerate()
            .filter(|(_, f)| f.audio == audio)
            .max_by_key(|(i, f)| {
                (
                    cap == 0 || f.height <= cap,
                    if cap > 0 && f.height > cap {
                        u32::MAX - f.height
                    } else {
                        f.height
                    },
                    f.ext == self.prefs.video,
                    std::cmp::Reverse(*i),
                )
            })
            .map(|(i, _)| i)
            .unwrap_or_default();
        self.default_output()
    }
    fn default_output(&mut self) {
        let Some(m) = self.media.as_ref() else { return };
        let f = &m.formats[self.format];
        let options = output_options(f);
        let pref = if f.audio {
            &self.prefs.audio
        } else {
            &self.prefs.video
        };
        self.output = if options.contains(pref) {
            pref.clone()
        } else {
            options[0].clone()
        }
    }
    fn save(&self, cx: &mut Context<Self>) {
        self.send(Request::Settings(self.prefs.clone()));
        cx.notify()
    }
    fn folder_picker(&self, kind: usize, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(path) = paths.pop() {
                            match kind {
                                0 => s.folder = path,
                                1 => s.prefs.folder = path,
                                _ => s.prefs.binaries = path,
                            }
                            if kind != 0 {
                                s.save(cx)
                            }
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.error = "Could not open the system folder picker".into(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn path(&self, kind: usize, p: Palette, cx: &Context<Self>) -> Div {
        let path = match kind {
            0 => &self.folder,
            1 => &self.prefs.folder,
            _ => &self.prefs.binaries,
        };
        let label = if path.as_os_str().is_empty() {
            "Bundled / PATH".into()
        } else {
            path.display().to_string()
        };
        row().min_w_0().child(caption(label, p)).child(
            tool(
                ["folder", "default", "bin"][kind],
                "folder-open",
                "Choose folder",
            )
            .on_click(cx.listener(move |s, _, _, cx| s.folder_picker(kind, cx))),
        )
    }
    fn enqueue(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = filename(&self.name.read(cx).value());
        if name.is_empty() {
            self.error = "Enter a file name".into();
            cx.notify();
            return;
        }
        let Some(m) = self.media.take() else { return };
        self.exiting_media = Some(m.clone());
        self.send(Request::Add(Box::new(Job {
            url: m.url,
            name,
            folder: self.folder.clone(),
            thumbnail: self.thumb.clone(),
            format: m.formats[self.format].clone(),
            output: self.output.clone(),
            sub: self.sub.clone(),
            playlist: m.playlist,
            ..Default::default()
        })));
        self.error.clear();
        set(&self.url, String::new(), w, cx);
        self.page(0, w, cx)
    }
    pub fn panel(&self, m: &Media, p: Palette, cx: &Context<Self>) -> AnyElement {
        let f = &m.formats[self.format];
        let mut content = col()
            .id("options")
            .overflow_y_scroll()
            .flex_1()
            .p_4()
            .gap_2()
            .child(library::thumbnail(&self.thumb, 318., 133., p))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(m.title.clone()),
            )
            .child(caption(
                format!(
                    "{}  ·  {}  {}",
                    m.site,
                    if m.duration > 0 {
                        library::time(m.duration)
                    } else {
                        "—".into()
                    },
                    m.author
                ),
                p,
            ));
        if m.playlist {
            content = content.child(caption("Entire playlist · quality based on first item", p))
        }
        let mut kinds = row().gap_1();
        for (audio, label) in [(false, "Video"), (true, "Audio")] {
            if m.formats.iter().any(|a| a.audio == audio) {
                kinds = kinds.child(
                    row()
                        .id(label)
                        .h(px(30.))
                        .flex_1()
                        .justify_center()
                        .rounded(px(5.))
                        .bg(if f.audio == audio { p.selected } else { p.bg })
                        .cursor_pointer()
                        .hover(|d| d.text_color(p.accent))
                        .child(label)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.choose_default(audio);
                            cx.notify()
                        })),
                )
            }
        }
        let ids: Vec<_> = m
            .formats
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.audio == f.audio).then_some(i))
            .collect();
        let labels: Vec<_> = ids
            .iter()
            .map(|&i| {
                let a = &m.formats[i];
                format!("{} · {}", a.quality, a.ext)
            })
            .collect();
        let source = labels[ids.iter().position(|i| *i == self.format).unwrap()].clone();
        let options = output_options(f);
        content = content
            .child(kinds)
            .child(line(
                "Source",
                choices("source", source, labels, cx, move |s, i, _, _| {
                    s.format = ids[i];
                    s.default_output()
                }),
                p,
            ))
            .child(line(
                "Output",
                choices(
                    "output",
                    self.output.clone(),
                    options.clone(),
                    cx,
                    move |s, i, _, _| s.output = options[i].clone(),
                ),
                p,
            ));
        if let Some(size) = f.bytes {
            content = content.child(caption(
                format!("Source size ≈ {:.1} MiB", size as f64 / 1048576.),
                p,
            ))
        }
        if !m.subs.is_empty() {
            let mut subs = vec!["Off".into()];
            subs.extend(m.subs.clone());
            content = content.child(line(
                "Subtitles",
                choices(
                    "subs",
                    if self.sub.is_empty() {
                        "Off".into()
                    } else {
                        self.sub.clone()
                    },
                    subs.clone(),
                    cx,
                    move |s, i, _, _| {
                        s.sub = if i == 0 {
                            String::new()
                        } else {
                            subs[i].clone()
                        }
                    },
                ),
                p,
            ))
        }
        content = content
            .child(caption("File name", p))
            .child(Input::new(&self.name).small())
            .child(self.path(0, p, cx));
        let panel = col()
            .w(px(350.))
            .h_full()
            .flex_shrink_0()
            .bg(p.rail)
            .border_l_1()
            .border_color(p.line)
            .child(
                row()
                    .px_4()
                    .h(px(46.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("New download"),
            )
            .child(content)
            .child(
                row()
                    .p_3()
                    .border_t_1()
                    .border_color(p.line)
                    .justify_end()
                    .child(
                        Button::new("cancel")
                            .ghost()
                            .label("Cancel")
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss(w, cx))),
                    )
                    .child(
                        primary("start", "Download", "download", p)
                            .on_click(cx.listener(|s, _, w, cx| s.enqueue(w, cx))),
                    ),
            );
        panel.into_any_element()
    }
    fn preference(
        &self,
        label: &'static str,
        changed: bool,
        control: impl IntoElement,
        p: Palette,
        cx: &Context<Self>,
        reset: impl Fn(&mut Screen) + 'static,
    ) -> Div {
        row()
            .min_h(px(38.))
            .justify_between()
            .child(
                row()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_size(px(BODY)).text_color(p.text).child(label))
                    .child(div().w(px(30.)).flex_shrink_0().when(changed, |d| {
                        d.child(
                            tool(
                                SharedString::from(format!("reset-{label}")),
                                "undo-2",
                                "Reset to default",
                            )
                            .on_click(cx.listener(
                                move |s, _, w, cx| {
                                    reset(s);
                                    theme(&s.prefs, w, cx);
                                    s.save(cx)
                                },
                            )),
                        )
                    })),
            )
            .child(control)
    }
    pub fn settings(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let prefs = &self.prefs;
        let section = |label: &'static str| {
            div()
                .mt_3()
                .pb_2()
                .border_b_1()
                .border_color(p.line)
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        };
        let defaults = Settings {
            folder: clipx_platform::directories().1,
            ..Default::default()
        };
        macro_rules! preference {
            ($field:ident,$label:literal,$control:expr) => {
                self.preference($label, prefs.$field != defaults.$field, $control, p, cx, {
                    let value = defaults.$field.to_owned();
                    move |s| s.prefs.$field = value.to_owned()
                })
            };
        }
        macro_rules! toggle {
            ($field:ident,$label:literal) => {
                preference!(
                    $field,
                    $label,
                    gpui_component::switch::Switch::new(concat!("switch-", $label))
                        .checked(prefs.$field)
                        .color(p.accent)
                        .accessibility_label($label)
                        .tab_stop(true)
                        .on_change(cx.listener(|s, value: &bool, w, cx| {
                            s.prefs.$field = *value;
                            theme(&s.prefs, w, cx);
                            s.save(cx)
                        }))
                )
            };
        }
        macro_rules! choice {
            ($field:ident,$label:literal,$options:expr) => {
                preference!(
                    $field,
                    $label,
                    choices(
                        $label,
                        prefs.$field.to_string(),
                        $options.iter().map(ToString::to_string).collect(),
                        cx,
                        |s, i, w, cx| {
                            s.prefs.$field = $options[i].into();
                            theme(&s.prefs, w, cx);
                            s.save(cx)
                        }
                    )
                )
            };
        }
        col()
            .id("settings-scroll")
            .overflow_y_scroll()
            .flex_1()
            .px_6()
            .pb_6()
            .gap_1()
            .child(section("General"))
            .child(toggle!(clipboard, "Check clipboard on focus"))
            .child(toggle!(notifications, "Desktop notifications"))
            .child(toggle!(minimize, "Minimize on close"))
            .child(section("Appearance"))
            .child(choice!(theme, "Theme", ["Dark", "Light", "Automatic"]))
            .child(toggle!(reduce, "Reduce Motion"))
            .child(section("Downloads"))
            .child(preference!(folder, "Default folder", self.path(1, p, cx)))
            .child(choice!(
                limit,
                "Simultaneous downloads",
                [1usize, 2, 3, 4, 5, 6, 7, 8]
            ))
            .child(choice!(
                video,
                "Preferred video format",
                ["mp4", "webm", "mkv"]
            ))
            .child(choice!(
                audio,
                "Audio format",
                ["mp3", "m4a", "opus", "flac", "wav", "best"]
            ))
            .child(choice!(
                quality,
                "Preferred height (0 = best)",
                [0u32, 480, 720, 1080, 1440, 2160]
            ))
            .child(section("Advanced"))
            .child(preference!(binaries, "Tools folder", self.path(2, p, cx)))
            .child(section("About"))
            .child("ClipX  ·  v0.1 Alpha")
            .child(caption(self.versions.clone(), p))
            .child(
                Button::new("quit")
                    .small()
                    .label("Quit ClipX")
                    .on_click(|_, _, cx| cx.quit()),
            )
            .into_any_element()
    }
}

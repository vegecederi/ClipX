use super::*;
use std::borrow::Cow;
pub const UI_FONT: &str = "JetBrains Mono";
pub const META_FONT: &str = "Adwaita Mono";
pub const BODY: f32 = 14.;
pub const SECONDARY: f32 = 12.;
pub const RAIL_W: f32 = 222.;
pub const RAIL_SMALL: f32 = 62.;
pub fn load_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Bold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/AdwaitaMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/AdwaitaMono-Bold.ttf")),
    ];
    cx.text_system()
        .add_fonts(fonts)
        .expect("Load bundled fonts");
    for family in [UI_FONT, META_FONT] {
        let id = cx.text_system().resolve_font(&font(family));
        assert!(
            cx.text_system()
                .get_font_for_id(id)
                .is_some_and(|f| f.family.as_ref() == family),
            "Bundled font could not be resolved: {family}"
        );
        eprintln!("ClipX font resolved: {family}");
    }
}
pub fn spring(target: f32, reduce: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(1200., 69.3, 1.))
        .to(target)
        .with_epsilon(0.005)
        .playback(if reduce {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        })
}
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if path == "simple.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/simple.svg"
            ))));
        }
        gpui_kit_assets::AllAssets.load(path)
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        gpui_kit_assets::AllAssets.list(path)
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub rail: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub text: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub ink: Hsla,
    pub ok: Hsla,
    pub bad: Hsla,
}
impl Palette {
    pub fn new(light: bool) -> Self {
        let [
            bg,
            rail,
            line,
            hover,
            selected,
            text,
            dim,
            accent,
            ink,
            ok,
            bad,
        ] = if light {
            [
                0xffffff, 0xf6f7fa, 0xe2e4ea, 0xebeef4, 0xdfe4ed, 0x20232a, 0x626976, 0x355ece,
                0xffffff, 0x137555, 0xb33940,
            ]
        } else {
            [
                0x17181b, 0x121316, 0x2c2e34, 0x24262c, 0x303239, 0xedeef2, 0xa1a6b1, 0xaac4ff,
                0x14213b, 0x80d8b0, 0xff938f,
            ]
        }
        .map(|c| rgb(c).into());
        Self {
            bg,
            rail,
            line,
            hover,
            selected,
            text,
            dim,
            accent,
            ink,
            ok,
            bad,
        }
    }
}
pub fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
pub fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
pub fn icon(name: &str) -> Icon {
    Icon::default().path(format!("icons/{name}.svg"))
}
pub fn tool(id: impl Into<ElementId>, name: &str, tip: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon(name))
        .tooltip(tip)
}
pub fn caption(s: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .font_family(META_FONT)
        .text_size(px(SECONDARY))
        .text_color(p.dim)
        .truncate()
        .child(s.into())
}
pub fn primary(id: &'static str, label: &'static str, name: &str, p: Palette) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .rounded(px(if id == "new" { 20. } else { 6. }))
        .px_3()
        .h(px(36.))
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .focus(|d| d.border_1().border_color(p.text))
        .bg(p.accent)
        .text_color(p.ink)
        .font_weight(FontWeight::SEMIBOLD)
        .when(id != "new", |d| {
            d.hover(|d| d.opacity(0.91)).active(|d| d.opacity(0.78))
        })
        .child(icon(name))
        .child(label)
}
pub fn title(w: &Window, p: Palette) -> impl IntoElement {
    let max = w.is_maximized();
    TitleBar::new()
        .bg(p.rail)
        .border_color(p.line)
        .pl(px(7.))
        .window_controls(!cfg!(target_os = "linux"))
        .child(
            row()
                .gap(px(6.))
                .child(svg().path("simple.svg").size(px(20.)).text_color(p.text))
                .child(div().font_weight(FontWeight::BOLD).child("ClipX"))
                .child(
                    caption("v0.1 Alpha", p)
                        .text_size(px(11.))
                        .border_1()
                        .border_color(p.line)
                        .rounded(px(4.))
                        .px_1()
                        .bg(p.rail),
                ),
        )
        .when(cfg!(target_os = "linux"), |bar| {
            bar.child(
                row()
                    .gap_1()
                    .pr_1()
                    .child(tool("min", "minus", "Minimize").on_click(|_, w, _| w.minimize_window()))
                    .child(
                        tool(
                            "max",
                            if max { "copy" } else { "square" },
                            if max { "Restore" } else { "Maximize" },
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                    .child(tool("close", "x", "Close").on_click(|_, w, cx| close(w, cx))),
            )
        })
}

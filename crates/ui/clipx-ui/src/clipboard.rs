use super::*;
use gpui_base::input::{InputBaseState, InputModeKind};
use gpui_component::input::TextareaState;
use std::sync::Mutex;

// GPUI 0.3 implements its async clipboard API by reading synchronously on
// Linux. Keep native handles and potentially blocking pipes off the UI thread.
struct Flight {
    automatic: bool,
    reply: async_channel::Sender<String>,
}

static FLIGHT: Mutex<Option<Flight>> = Mutex::new(None);

pub(super) fn read(
    cx: &App,
    automatic: bool,
) -> Option<impl Future<Output = Option<String>> + use<>> {
    let mut flight = FLIGHT.lock().unwrap();
    if automatic
        && flight
            .as_ref()
            .is_some_and(|f| !f.automatic && !f.reply.is_closed())
    {
        return None;
    }
    let (reply, receiver) = async_channel::bounded(1);
    // Supersede the old consumer without starting a parallel native read.
    let start = flight.replace(Flight { automatic, reply }).is_none();
    if start
        && std::thread::Builder::new()
            .name("clipx-clipboard".into())
            .spawn(|| {
                let text = clipx_platform::read_clipboard_text(|| {
                    FLIGHT
                        .lock()
                        .unwrap()
                        .as_ref()
                        .is_none_or(|f| f.reply.is_closed())
                });
                if let Some(flight) = FLIGHT.lock().unwrap().take() {
                    let _ = flight.reply.try_send(text);
                }
            })
            .is_err()
    {
        *flight = None;
    }
    let timer = cx.background_executor().timer(Duration::from_secs(2));
    Some(futures_lite::future::race(
        async move { receiver.recv().await.ok() },
        async move {
            timer.await;
            Some(String::new())
        },
    ))
}

// Capture both keyboard and context-menu Paste before gpui-base's synchronous
// handler. Only apply the result to the original, still-focused selection.
pub(super) fn input(field: &Field, input: Input) -> Div {
    guard(field, false, input)
}

/// [`input`] for a multi-line field, which keeps the line breaks of what is pasted.
pub(super) fn multiline(field: &Entity<TextareaState>, input: impl IntoElement) -> Div {
    guard(field, true, input)
}

fn guard<M: InputModeKind>(
    field: &Entity<InputBaseState<M>>,
    multiline: bool,
    input: impl IntoElement,
) -> Div {
    let field = field.downgrade();
    div()
        .w_full()
        .capture_action(move |_: &gpui_base::input::Paste, w, cx| {
            cx.stop_propagation();
            let Some(field) = field.upgrade() else { return };
            field.update(cx, |state, cx| {
                if !state.is_editable() {
                    return;
                }
                let value = state.value();
                let selections = state.selections();
                let Some(read) = read(cx, false) else { return };
                cx.spawn_in(w, async move |field, cx| {
                    let Some(text) = read.await else { return };
                    if text.is_empty() {
                        return;
                    }
                    let _ = field.update_in(cx, |state, w, cx| {
                        if state.focus_handle(cx).is_focused(w)
                            && state.is_editable()
                            && state.value() == value
                            && state.selections() == selections
                        {
                            let text = text.replace("\r\n", "\n").replace('\r', "\n");
                            state.replace(
                                if multiline {
                                    text
                                } else {
                                    text.replace('\n', " ")
                                },
                                w,
                                cx,
                            );
                        }
                    });
                })
                .detach();
            });
        })
        .child(input)
}

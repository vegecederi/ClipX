//! The threads behind the panel: one per reply, and one that writes the history.

use super::Services;
use clipx_ai::{
    AiProvider, Error, Secret,
    agent::{self, Event, Options},
    chat::{Notice, Turn},
    history::{Conversation, Store},
};
use clipx_core::assistant::ClippySettings;
use clipx_platform::secrets;
use std::sync::{Arc, atomic::AtomicBool};

pub(super) enum Write {
    Save(Box<Conversation>),
    Delete(u64),
}

/// Writes in order, off the interface thread.
pub(super) fn history_writer(store: Store) -> async_channel::Sender<Write> {
    let (sender, received) = async_channel::unbounded();
    std::thread::spawn(move || {
        while let Ok(write) = received.recv_blocking() {
            let done = match write {
                Write::Save(conversation) => store.save(&conversation),
                Write::Delete(id) => store.delete(id),
            };
            if let Err(error) = done {
                tracing::warn!("the Clippy history could not be written: {error}");
            }
        }
    });
    sender
}

fn key(settings: &ClippySettings, provider: AiProvider) -> Result<Option<Secret>, Error> {
    if !provider.uses_api_key() {
        return Ok(None);
    }
    match secrets::get(&settings.credential_account(provider)) {
        Ok(key) => Ok(key.and_then(Secret::new)),
        Err(_) if provider.requires_api_key() => Err(Error::MissingKey),
        Err(_) => Ok(None),
    }
}

fn connect(settings: &ClippySettings) -> Result<(AiProvider, Box<dyn clipx_ai::Provider>), Error> {
    let provider = settings.provider.ok_or(Error::InvalidModel)?;
    let key = key(settings, provider)?;
    let connection = clipx_ai::connect(provider, &settings.base_url(provider), key)?;
    Ok((provider, connection))
}

/// Asks for a name for a conversation that starts with `message`. The channel closes
/// without one when it cannot be had.
pub(super) fn title(
    services: Services,
    settings: ClippySettings,
    message: String,
) -> async_channel::Receiver<String> {
    let (sender, received) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _runtime = services.runtime.enter();
        if let Ok((_, connection)) = connect(&settings)
            && let Some(name) =
                clipx_ai::title::generate(connection.as_ref(), &settings.model(), message)
        {
            let _ = sender.try_send(name);
        }
    });
    received
}

/// Answers the last message of `conversation`. The channel closes when the reply is over.
pub(super) fn reply(
    services: Services,
    settings: ClippySettings,
    mut conversation: Conversation,
    cancel: Arc<AtomicBool>,
) -> async_channel::Receiver<Event> {
    let (sender, received) = async_channel::unbounded();
    std::thread::spawn(move || {
        // The download lookup runs on the application's Tokio runtime.
        let _runtime = services.runtime.enter();
        let mut emit = |event| {
            // Dropping an unsent confirmation declines it.
            let _ = sender.try_send(event);
        };
        let connected = connect(&settings);
        match connected {
            Ok((provider, connection)) => {
                let options = Options {
                    provider,
                    model: settings.model(),
                    instructions: settings.system_instructions.clone(),
                    temperature: settings.temperature,
                    max_output_tokens: settings.max_output_tokens,
                    confirm_actions: settings.confirm_actions,
                };
                agent::run(
                    connection.as_ref(),
                    &options,
                    &mut conversation,
                    &services.toolbox,
                    &mut emit,
                    &cancel,
                );
            }
            Err(error) => emit(Event::Turn(Turn::Assistant {
                text: String::new(),
                calls: Vec::new(),
                raw: None,
                notice: Some(Notice::Failed(error)),
            })),
        }
    });
    received
}

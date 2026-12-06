//! "Bindle hasn't been set up yet" reminder, as a freedesktop notification
//! with actions. Talks D-Bus directly so it works without libnotify.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_core::Stream;
use zbus::Variant as Value;
use zbus::message::Type;
use zbus::{Connection, MatchRule, Message, MessageStream, Proxy};

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// Give up waiting after this long, so the login process doesn't linger.
const WAIT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    /// "Set up now" (or the notification body was clicked).
    Open,
    /// "Don't remind me".
    Dismiss,
    /// Closed or expired without a choice.
    Ignored,
}

/// Map a notification action key to the user's choice.
pub fn choice_for(action: &str) -> Choice {
    match action {
        "default" | "open" => Choice::Open,
        "dismiss" => Choice::Dismiss,
        _ => Choice::Ignored,
    }
}

/// For notification `id`: Some(Some(key)) a button, Some(None) closed.
fn signal_for(msg: &Message, id: u32) -> Option<Option<String>> {
    let header = msg.header();
    let member = header.member()?.to_string();
    match member.as_str() {
        "ActionInvoked" => {
            let (got, action): (u32, String) = msg.body().deserialize().ok()?;
            (got == id).then_some(Some(action))
        }
        "NotificationClosed" => {
            let (got, _reason): (u32, u32) = msg.body().deserialize().ok()?;
            (got == id).then_some(None)
        }
        _ => None,
    }
}

/// Show the reminder and block until the user acts on it, it closes, or
/// `WAIT` passes. Errors when there is no session bus, no notification server,
/// or one that can't show buttons (the caller then opens the wizard instead).
pub fn remind() -> Result<Choice> {
    let actions = [("open", "Set up now"), ("dismiss", "Don't remind me")];
    let action = show(
        "Finish setting up your system",
        "Bindle hasn't been set up yet. Pick drivers, apps and tweaks for this machine.",
        &actions,
    )?;
    Ok(action.as_deref().map_or(Choice::Ignored, choice_for))
}

/// A notification with buttons (`(key, label)`; clicking the body counts as
/// the first), through whatever notification server runs (on uQ, noti-fi).
/// Blocks until a button is pressed (its key), it closes or `WAIT` passes (None).
pub fn show(summary: &str, body: &str, buttons: &[(&str, &str)]) -> Result<Option<String>> {
    let (proxy, signals, id) = zbus::block_on(send(summary, body, buttons))?;
    // Wait on the signals in a thread of their own, so the wait can time out.
    let first = buttons.first().map(|(k, _)| k.to_string());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(zbus::block_on(choice(signals, id)));
    });
    match rx.recv_timeout(WAIT) {
        Ok(Some(a)) if a == "default" => Ok(first),
        Ok(a) => Ok(a),
        Err(_) => {
            // Don't leave a button behind that nothing is listening to.
            let _: Result<(), _> = zbus::block_on(proxy.call("CloseNotification", &(id,)));
            Ok(None)
        }
    }
}

/// Send the notification, subscribed to its signals first so a fast click can't be missed.
async fn send(summary: &str, body: &str, buttons: &[(&str, &str)]) -> Result<(Proxy<'static>, MessageStream, u32)> {
    let conn = Connection::session().await.context("no D-Bus session bus")?;
    let proxy = Proxy::new(&conn, DEST, PATH, DEST).await?;
    let caps: Vec<String> = proxy.call("GetCapabilities", &()).await.context("no notification server")?;
    if !caps.iter().any(|c| c == "actions") {
        bail!("the notification server doesn't support buttons");
    }
    let rule = MatchRule::builder().msg_type(Type::Signal).interface(DEST).path(PATH).build()?;
    let signals = MessageStream::for_match_rule(rule, &conn, std::num::NonZeroUsize::new(16)).await?;

    let mut actions: Vec<&str> = vec![];
    if let Some((_, label)) = buttons.first() {
        actions.extend(["default", label]);
    }
    for (key, label) in buttons {
        actions.extend([*key, *label]);
    }
    let mut hints: HashMap<&str, Value> = HashMap::new();
    hints.insert("desktop-entry", Value::from("bindle"));
    hints.insert("resident", Value::from(true));
    hints.insert("urgency", Value::from(1u8));
    // Bindle's notifications are about updates: the sound theme's update sound (uQ's packs have one).
    hints.insert("sound-name", Value::from("software-update-available"));
    let id: u32 = proxy
        .call("Notify", &("Bindle", 0u32, "bindle", summary, body, actions.as_slice(), hints, 0i32))
        .await
        .context("no notification server")?;
    Ok((proxy, signals, id))
}

/// The button pressed on notification `id` (None: closed, or the stream ended).
async fn choice(mut signals: MessageStream, id: u32) -> Option<String> {
    loop {
        let next = std::future::poll_fn(|cx| std::pin::Pin::new(&mut signals).poll_next(cx)).await?;
        if let Some(action) = next.ok().as_ref().and_then(|m| signal_for(m, id)) {
            return action;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_actions() {
        assert_eq!(choice_for("default"), Choice::Open);
        assert_eq!(choice_for("open"), Choice::Open);
        assert_eq!(choice_for("dismiss"), Choice::Dismiss);
        assert_eq!(choice_for("something-else"), Choice::Ignored);
    }
}

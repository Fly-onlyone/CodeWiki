---
tags: [core, codewiki-app, module]
---

# Notifier Module

> Windows notifications the app sends itself, from a thread of its own.

## What it does

GPUI sends a notification on the app's thread, inside an update of the app. The call waits for Windows, and while it waits Windows delivers the messages of the app's window. A window on screen is then asked to draw in the middle of the update, cannot, and GPUI logs an error for each frame it had to skip (seen on 2026-11-29: nine `RefCell already borrowed` errors for one notification). A window that is hidden or minimized draws nothing, so GPUI's way is sound there, and `notify_user` keeps it for those.

News that comes while the window is on screen behind another window needs a notification too, and gets it from here. The thread has no window: while it waits for Windows, nothing is delivered to anyone. It owns everything of Windows it makes, and a click comes back through the function given to `Sender::start`, on a thread of Windows' own.

What it shows is what GPUI shows (`system_notifications.rs` of `gpui-pre-windows`): the same content and the same tag for a notice, so a notification sent one way takes the place of one sent the other way. The app's name and icon above it are the registry's, which `identity::register` writes; a notifier made by id needs nothing else.

## Source

- `crates/codewiki-app/src/notifier.rs` — module `codewiki_app::notifier`

## How it works

1. `AppView::send_own_notification` in [[codewiki-app]] calls `Sender::start`. `Sender::start` calls `run`. `run` calls `show`.

## Items

- `const MAX_HELD: usize` — the most notifications kept to hear a click on: Windows tells a click only to a notification the app still holds.
- `type Clicked = Arc<dyn Fn(String, Option<String>) + Send + Sync>` — what a click on a notification is told to: the key of its notice, and the id of its button, `None` for a click on its body.
- `struct Job` — one notification to show.
- `pub struct Sender` — the way to the thread that shows notifications.
- `fn run(app_id: &str, inbox: &mpsc::Receiver<Job>, clicked: &Clicked)` — show each notification that is asked for, until the `Sender` is gone.
- `show` — private function, returns `windows::core::Result<()>`; called by `run`.
- `fn windows_tag(key: &str) -> String` — the tag Windows knows the notification of the notice `key` by. Windows takes at most 64 characters, so the key is hashed, as GPUI hashes it: a notification sent either way has the same tag and replaces the other.
- `fn toast_xml(title: &str, body: &str, action: Option<&str>) -> String` — the content of a notification, as Windows reads it: the title, the body (empty when there is none), the one button when the notice has an action, and no sound.
- `fn escape(text: &str) -> String` — `text` as it stands in XML, between tags or in an attribute. A character XML does not allow is left out: a document with one is refused whole.

## Depends on

- [[Toasts Module]] — uses `ACTION_ID`, `Notice`
- [[Review Module]] — uses `name`

## Used by

- [[codewiki-app]] — from `AppView`, `send_own_notification`

## See also

- [[_index]]
- [[codewiki-app]]

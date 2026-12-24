---
tags: [core, codelore-app, module]
---

# Notifier Module

> Windows notifications the app sends itself, from a thread of its own.

## What it does

Shows a Windows notification for a `Notice` from a thread of its own, so the app's window is never asked to draw in the middle of an update.

GPUI sends a notification on the app's thread, inside an update of the app. The call waits for Windows, and while it waits Windows delivers the messages of the app's window. A window on screen is asked to draw, cannot, and GPUI logs a `RefCell already borrowed` error for each skipped frame (nine for one notification, seen on 2026-11-29). A hidden or minimized window draws nothing, so GPUI's own way is fine there and stays in use.

News that comes while the window is on screen behind another window gets its notification from this module. The thread has no window, so nothing is delivered to anyone while it waits.

It shows what GPUI shows: the same content and the same tag. A notification sent one way replaces one sent the other way. The app name and icon come from the registry entry that `identity::register` writes.

## Source

- `crates/codelore-app/src/notifier.rs` — module `codelore_app::notifier`

## How it works

`Sender::start` makes a channel and spawns a thread named `notifications` that runs `run`. It returns `None` if the thread cannot start. The caller (`AppView::send_own_notification`) then calls `Sender::show` with a `Notice`. `show` turns it into a `Job` (key, title, body, optional button label) and sends it down the channel. It returns false when the thread is gone.

`run` takes jobs one by one until the `Sender` is dropped. For each job it calls the private `show`:

- On the first job it creates the Windows notifier by app id and reads its setting once. If Windows has notifications off for the app, it logs a warning.
- It builds the XML with `toast_xml` and sets the tag from `windows_tag`.
- It hooks the click handler. A click calls the function given to `Sender::start` with the notice key and the button id. The id is `None` for a click on the body.
- If a notification with the same key is still held, it hides that one first, so the new one replaces it.
- It shows the notification and keeps it in a list, newest last. Only `MAX_HELD` (8) are kept; the oldest is dropped.

A failure is logged and the loop goes on.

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

## Used by

- [[codelore-app]] — from `AppView`, `send_own_notification`

## Tested by

5 tests inline in `crates/codelore-app/src/notifier.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app notifier::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/notifier.rs` hold the pure parts of the module in place: what goes into the notification XML and how a notice becomes a job.

- A notification always carries the title and the body (empty when there is none), and is always silent. The one button appears only when the notice has an action, sits after the visual part and before the audio element, and carries the id that the toast routing knows.
- Text from the user, such as a repository name, cannot break the document: the five XML special characters are escaped, characters XML forbids are dropped, and other Unicode passes through unchanged.
- The Windows tag is 16 hex digits, stable for one key, different for two different keys, and still short for a very long key.
- `Job::of` copies the key, title and button label from a `Notice` and turns a missing body into an empty string.

The app tests in `crates/codelore-app/src/app/tests.rs` check nothing about notifications. They cover the window, the toolbar, the find card, focus and the project lists, so they hold no promise of this module.

Unprotected: the thread, the channel and `Sender`, the calls into Windows, the click handler, the replacement of a held notification with the same key, the limit of held notifications, and the warning when notifications are off. The tag test also does not check that the hash equals GPUI's, so a change of hasher would pass.

## Gotchas

- The click function runs on a thread owned by Windows, not on the app's thread. It may only pass the click on.
- Windows tells a click only to a notification the app still holds. After 8 newer notifications, a click on an old one does nothing.
- If the user turned the app's notifications off, showing one succeeds and nothing appears. Only a single warning in the log says so.
- The tag is a hash of the key, 16 hex digits, because Windows takes at most 64 characters. It must stay the same hash as GPUI's, or the two ways stop replacing each other.
- `escape` drops characters XML forbids. Without that, Windows refuses the whole document, and a repository name could stop a notification.
- The XML always has a silent audio element: these notifications make no sound.

## See also

- [[_index]]
- [[codelore-app]]

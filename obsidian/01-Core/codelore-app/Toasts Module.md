---
tags: [core, codelore-app, module]
---

# Toasts Module

> Short messages for the user: what to show and where it goes.

## What it does

The app has short messages for the user: the backend connected, new proposals wait, a decision was made. This module holds what is shown and decides where each message goes. A message is a `Notice`. It shows as a toast in the window's corner while the window is on screen, and as a Windows notification while the window is hidden in the tray or minimized. News that comes unasked (new proposals) goes to both when the window is on screen but lies behind another window, since a toast there is gone before anyone sees it.

Nothing here draws or touches GPUI. `main.rs` draws the stack and calls this module for state. [[Notifier Module]] sends the Windows side.

## Source

- `crates/codelore-app/src/toasts.rs` — module `codelore_app::toasts`

## How it works

A `Notice` has a key, a tone, a topic (which gives the toast icon), a title, an optional body, an optional action button and a `throttle` flag.

`place(unasked, on_screen, in_front)` picks the target. Window not on screen: `Place::System`. On screen and in front: `Place::Toast`. On screen, behind another window, and the notice is unasked news: `Place::Both`. A reply to something the user did in the window stays a toast.

A toast goes to `Toasts::push`. At most three stay (`MAX_SHOWN`). The oldest is pushed out and fades. A notice with the key of a shown one replaces it and gets a new sequence number.

A Windows notification goes through `Toasts::offer`. A notice with `throttle` set and a key shown less than `SYSTEM_GAP` (one minute) ago waits. A newer notice with the same key replaces the waiting one. `take_due` returns the ones whose wait is over, and `next_due` says when to look again. `live` tells whether a key is still before the user, as a toast, a recent notification or a waiting notice.

`system` turns a notice into a Windows notification. Its tag is the key, and its one button, if the notice has an action, has the fixed id `ACTION_ID`. `Toasts::sent` keeps the last eight notices, so `route` can turn a click (by tag) into the action. A click on the button or the body works. Any other button id is ignored.

## Items

- `pub const MAX_SHOWN: usize` — the most toasts on screen at once. A new one beyond that pushes the oldest out.
- `const MAX_SENT: usize` — the most notices kept to answer a click on a Windows notification.
- `pub const ACTION_ID: &str` — the id of the one button a Windows notification has.
- `pub const SYSTEM_GAP: Duration` — the least time between two Windows notifications with one key that repeats (`Notice::throttle`), and how long one counts as live. Without it, proposals that keep coming would show a notification every 5 s, at each status poll.
- `pub enum Topic` — what a notice is about. It gives the icon of the notice's toast; a Windows notification has text only.
- `pub struct Notice` — one message for the user.
- `pub enum Place` — where a notice is shown.
- `pub fn place(unasked: bool, on_screen: bool, in_front: bool) -> Place` — where a notice goes. `on_screen` says that the window is neither hidden in the tray nor minimized, `in_front` that it is the window the user works in, and `unasked` that the notice is news that comes by itself (`Notice::throttle`: new proposals), not the result of what the user just did in the window. A window on screen may lie behind an editor or a terminal, where a toast is gone after a few seconds and nobody saw it. News that comes unasked then goes to Windows as well. Everything else keeps to the window while it is on screen: it answers something the user did there.
- `pub struct Toast` — A notice on screen. `seq` tells it apart from an earlier one with the same key.
- `pub enum Offer` — what becomes of a notice offered to Windows (`Toasts::offer`).
- `pub struct Toasts` — the toasts on screen, the ones that are leaving, and the notices sent to Windows.
- `pub fn system(notice: &Notice) -> SystemNotification` — the notice as a Windows notification.

## Depends on

- [[Action]] — uses `Action`

## Used by

- [[codelore-app]] — from `AppView`, `after_hide`, `dismiss_toast`, `handle_event`
- [[Notifier Module]] — from `of`, `show`, `toast_xml`
- [[Review Module]] — from `decided_notices`, `rise_notice`

## Tested by

22 tests inline in `crates/codelore-app/src/toasts.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/review/tests.rs`

```sh
cargo test -p codelore-app toasts::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app review::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/toasts.rs` need no window: they build `Notice` values and drive `Toasts` with a made-up clock. They hold these promises:

- A pushed toast shows, the newest is last, and a notice with the same key replaces the shown one and gets a new sequence number.
- At most three toasts stay, the oldest goes, and the list of leaving toasts stays bounded.
- `expire` removes only the toast that still has its sequence number, and `dismiss` removes by key.
- `system` makes a Windows notification tagged with the key, with an empty body when there is none and one button when there is an action. `route` runs the action for a click on the button or the body, also for an offered notice. A later notice with the same tag answers the click, and only the latest eight sent notices are kept.
- A throttled notice waits a minute after the last one with its key, and a notice that does not repeat is never held.
- `place` sends unasked news to Windows as well when the window lies behind another. A notice shown both ways still waits for Windows, and a toast drops the waiting notice with its key.
- `live` is true while a toast shows, while a notice waits, or for a minute after Windows showed it. Each topic has its own icon.

`crates/codelore-app/src/review/tests.rs` checks the notices that the review page builds: their title, body, tone, topic, action and that two of them have different keys. It does not drive the toast stack. The index also lists `crates/codelore-app/src/app/tests.rs`, which checks nothing here.

Unprotected: the drawing in `main.rs`, the real timers that call `expire` and `take_due`, and the actual send through [[Notifier Module]]. The order of push and then offer for `Place::Both` is kept only by the caller.

## Gotchas

- Order matters for `Place::Both`: push the toast first, then offer to Windows. `push` drops a waiting notice with the same key, so the other order would lose the notice that waits its minute for Windows.
- Expiry uses the sequence number. A timer of a replaced toast must not remove the newer one, so `expire` returns false for it.
- Only notices with `throttle` set are delayed. Others, such as the result of the user's own action, show at once.
- A `Topic::App` notice only goes to Windows, so its icon is never drawn.
- Only eight sent notices are kept, so a click on a very old Windows notification may do nothing. A later notice with the same tag also replaces the earlier one for clicks.

## See also

- [[_index]]
- [[codelore-app]]

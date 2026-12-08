---
tags: [core, codewiki-app]
---

# Toasts

> The toasts on screen, the ones that are leaving, and the notices sent to Windows.

## What it does

`Toasts` is the state behind the app's short messages. It keeps the toasts on screen (at most 3), the ones just removed that still fade out, and the notices sent to Windows. It also decides how often a repeating notice may reach Windows and what a click on a Windows notification does. It draws nothing: the app's main code decides where a notice goes and draws the stack with the snackbar component.

## Source

- `crates/codewiki-app/src/toasts.rs` — definition of `Toasts`

## How it works

`push` adds a toast and returns a sequence number. A notice with the same key replaces the old toast in place and gets a new number. If more than 3 are shown, the oldest moves to `leaving` through `leave`. `expire(seq)` and `dismiss(key)` also move a toast to `leaving`. The timer of a replaced toast holds an old number, so `expire` does nothing for it.

For Windows, `offer` shows a notice at once. A notice marked `throttle` (news that repeats at every status poll) waits when one with its key was shown less than `SYSTEM_GAP` (60 seconds) ago. A newer notice with the same key replaces the one that waits. `take_due` returns the notices whose wait is over, and `next_due` says how long until the next. `sent` remembers the last 8 notices so `route` can map a click, on the button or the body, to the notice's action. `live` tells whether a key is still before the user. The free function `place` picks toast, Windows, or both.

## Items

Declared as `pub struct Toasts`.

Members:

- `pub fn push(&mut self, notice: Notice) -> u64` — show a notice and return its sequence number, for `expire`. One with the same key is replaced and the new one is the newest.
- `pub fn expire(&mut self, seq: u64) -> bool` — take off the toast that still has this sequence number. Returns whether there was one: an older toast with the same key may have been replaced since, and its timer must not remove the newer one.
- `pub fn dismiss(&mut self, key: &str) -> bool` — take off the toast with this key. Returns whether there was one.
- `fn leave(&mut self, toast: Toast)` — private method; called by `Toasts::dismiss`, `Toasts::expire`, `Toasts::push`.
- `pub fn shown(&self) -> &[Toast]` — the toasts on screen, oldest first.
- `pub fn leaving(&self) -> &[Toast]` — the toasts that were just taken off, which are still fading out.
- `pub fn sent(&mut self, notice: &Notice)` — remember a notice that goes to Windows, so that a click on it can be answered by `Toasts::route`.
- `pub fn route(&self, tag: &str, action_id: Option<&str>) -> Option<Action>` — what a click on a Windows notification does: the action of the notice with this tag, for a click on its button or on its body. `None` for a notice with no action, and for one this app does not know.
- `pub fn offer(&mut self, notice: Notice, now: Instant) -> Offer` — offer a notice to Windows at `now`: it is shown at once, unless it is one that repeats (`Notice::throttle`) and one with its key was shown less than `SYSTEM_GAP` ago; then it waits.
- `pub fn take_due(&mut self, now: Instant) -> Vec<Notice>` — the notices whose wait is over at `now`, in the order they began to wait. Each is told again, as a toast or to Windows.
- `pub fn next_due(&self, now: Instant) -> Option<Duration>` — how long until the next waiting notice is due; `None` when none waits.
- `pub fn live(&self, key: &str, now: Instant) -> bool` — whether a notice with this key is still before the user: a toast on screen, or a Windows notification shown in the last `SYSTEM_GAP` or waiting to be.

## Depends on

- [[Toasts Module]] — uses `ACTION_ID`, `MAX_SENT`, `MAX_SHOWN`, `Notice`
- [[Action]] — uses `Action`
- [[Selection]] — uses `retain`

## Used by

- [[codewiki-app]] — from `AppView`, `dismiss_toast`, `handle_event`, `notify_user`

## Tested by

22 tests inline in `crates/codewiki-app/src/toasts.rs`.

```sh
cargo test -p codewiki-app toasts::
```

## What the tests protect

The inline tests drive `Toasts` directly with made-up notices and a fake clock, so they need no window and no Windows. They hold these promises of the type:

- `push` shows the notice, the newest is last, and a notice with the same key replaces the old one and gets a new sequence number.
- At most three toasts stay, and the list of leaving toasts stays bounded.
- `expire` removes only a toast that still has the sequence number, and `dismiss` removes by key.
- `offer` holds a repeating notice for a minute after the last one with its key, and never holds a notice that does not repeat. A notice that was also shown as a toast still waits for Windows, and a toast drops the waiting notice with its key.
- `route` runs the action for a click on the button or the body, does nothing useful for a notice with no action, and answers from the latest notice with a tag. `sent` keeps only the latest eight.
- `live` is true while a toast shows or for a minute after a Windows notification.

What they leave unprotected: `next_due` and `take_due` are exercised only through the waiting-a-minute case, so the order in which waiting notices come back has little direct checking. Nothing checks the callers in the app that must push before they offer, or the real timers that call `expire`.

## Gotchas

- Call `push` before `offer` when a notice goes both ways. `push` drops the waiting notice with its key, so the other order would lose the notice that waits its minute for Windows.
- `route` returns nothing for a button id other than `ACTION_ID`, for a notice without an action, and for a tag older than the last 8 sent.
- Only a notice with `throttle` set is ever held back; results of the user's own actions show at once.
- `leaving` is capped at the same size as `shown`, so old fading toasts are dropped early.
- A window on screen but behind another gets unasked news both as a toast and in Windows (`place`).

## See also

- [[_index]]
- [[Toasts Module]]

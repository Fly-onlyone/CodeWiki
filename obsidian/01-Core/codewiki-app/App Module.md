---
tags: [core, codewiki-app, module]
---

# App Module

> The app's view, `AppView`, by part: each file holds one group of its methods.

## Source

- `crates/codewiki-app/src/app/mod.rs` — module `codewiki_app::app`

## Items

Submodules: [[Diagram Draw Module]], [[Find Card Module]], [[Graph View Module]], [[Init Module]], [[Menus Module]], [[Page Module]], [[Render Module (app)]], [[Repos Module (app)]], [[Tabs Module]], [[Toolbar Module]].

## Depends on

- [[Find Card Module]] — uses `FIND_FIELD_LEAST`, `FIND_FIELD_MIN_WIDTH`, `FIND_ICON_BUTTON`, `FindCard`
- [[codewiki-app]] — uses `Repo`, `SEARCH_HINT`, `SEARCH_HINT_SHORT`, `first_bounds`
- [[Toolbar Module]] — uses `search_hint`, `toolbar_fit`
- [[cw-core]] — uses `APP_NAME`
- [[Menus Module]] — uses `recent_menu_entries`
- [[Render Module (app)]] — uses `window_title`
- [[Repos Module (app)]] — uses `parse_repos`
- [[Tray Module]] — uses `RECENT_ROWS`

## Tested by

13 tests inline in `crates/codewiki-app/src/app/mod.rs`.

```sh
cargo test -p codewiki-app app::tests::
```

## See also

- [[_index]]
- [[codewiki-app]]

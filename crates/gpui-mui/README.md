# gpui-mui

Material UI's components and Motion's springs, drawn natively with
[GPUI](https://www.gpui.rs/) through [gpui-kit](https://crates.io/crates/gpui-kit).

This is an **unofficial** port. It is not affiliated with, endorsed by or
sponsored by Material UI (MUI) or Motion. Each component follows the anatomy,
sizes and behaviour of its Material UI namesake, with the changes the
TradingAgent theme makes to it; every number copied from upstream names its
source file in a comment. It currently follows **Material UI 9.6.0** and
**Motion 15.0.1**. `NOTICE` holds both projects' licenses.

It was written for the CodeWiki desktop app and lives in its repository.

## What is in it

- Controls: buttons and icon buttons, checkbox, switch, tabs, text field,
  select, menu, list rows and folders, autocomplete list, alerts, chips,
  progress bars, tooltips, snackbar, paper, card, divider, typography.
- `motion`: Motion's spring presets, entrances and stagger; `ripple`, the
  press ripple; `interaction`, how strongly a control answers hover, press
  and selection.
- `tokens`: MUI's durations, easings, elevations, state opacities and type
  scale. `contrast`: WCAG contrast arithmetic.

GPUI cannot scale an element, blur what is behind one, clip to rounded
corners or space letters apart; the module docs say how each is worked around.

## Keys

Following Material UI 9.6.0: in a row of tabs, one tab is the tab stop and the
arrow keys, Home and End move the focus along it (`Tabs`); typing on a closed
select chooses the next choice that begins with the letters typed (`Select`).

A row of tabs is one tab stop only if nothing inside a tab is another: give a
button in a tab, such as a close button, `IconButton::tab_stop(false)`. Give
each tab a `Tab::key` when tabs can close or move, so that the focus stays
with its tab.

Typing on a closed select is off until the host asks for it with
`Select::typeahead`, because each key that finds another choice makes it at
once. Enable it only for a select whose change is cheap and idempotent and
takes effect before the next key, such as a theme or a zoom level. Leave it
off where a choice starts a request whose answers can come back in another
order: the setting could end on one choice and the control on another.

## Not ported

Things Material UI 9.6.0 and Motion 15.0.1 ship that this crate leaves out:

- **The focus ring** (`theme.focusVisible`): off by default upstream. The
  controls keep TradingAgent's ring (`base::focus_ring`).
- **`colorSpace`**: off by default upstream; colors come from the gpui-kit
  theme, not from a CSS color space.
- **Density scaling**: off by default upstream; sizes are the ones MUI has
  without it, scaled only by the host's zoom (`scale::set_scale`).
- **The `reducedMotion` modes** (`theme.motion.reducedMotion`): a host has its
  own setting, `motion_scale`, and GPUI's `reduce_motion`.
- **Roving focus in `Menu` and `Select`'s list** (`MenuList`): MUI moves DOM
  focus from row to row. A menu here keeps the focus on one handle and moves a
  highlight, so it already is one tab stop, and the arrow keys, Home and End
  already move through it.
- **Typing a letter in a `Menu`** to jump to a row (`MenuList`'s text
  navigation): not built, and unchanged from Material UI 6.
- **Autocomplete's right-click and inline completion**: the crate has the list
  only (`autocomplete::Listbox`); the field, and what a press on it does, are
  the host's.
- **Keys that open a closed `Select`**: Enter and Space open it, as they do any
  control; ArrowUp and ArrowDown do not.
- **Right-to-left layouts**: upstream swaps Left and Right in a row of tabs
  when the theme's direction is `rtl` (`useRovingTabIndex`'s `isRtl`). The
  crate lays its controls out left to right only, and the arrows always move
  the way they point.
- **`selectionFollowsFocus`** on `Tabs`: off by default upstream, and not
  offered here. The arrow keys move the focus only; Enter or Space selects.

## Using it

The crate is not on crates.io yet. Add it as a git dependency:

```toml
[dependencies]
gpui-mui = { git = "https://github.com/Fly-onlyone/CodeWiki", tag = "gpui-mui-0.1.0" }
```

The repository may be private: cargo then needs git credentials for it
(`net.git-fetch-with-cli = true` in `.cargo/config.toml` lets cargo use the
git client's). A project that runs `cargo deny` must allow this git source in
`deny.toml` (`[sources] allow-git`).

The crate depends on gpui-kit `0.9.1` or any later 0.9.x. It is built and tested
against 0.9.1; a consumer who meets a break with a later 0.9.x should pin
`=0.9.1`.

## Setting up a host

gpui-kit is set up as in any program that uses it: `gpui_kit::init(cx)` when
the application starts, before a window opens. Then three things for this
crate, once, at start:

1. **Assets.** The controls draw a few Material Icons, which `gpui_mui::Assets`
   serves; for any other path it hands over to gpui-kit's own assets, which
   the kit's components need. Use it as the application's asset source, or
   serve your own files first and hand every other path to it:

   ```rust
   let app = gpui_kit::application().with_assets(gpui_mui::Assets);
   ```

2. **Scale.** Sizes are in design units. `gpui_mui::scale::px` turns them
   into GPUI's pixels at the factor set with `scale::set_scale` (1 until
   then), so a host that zooms sets its zoom there and uses the same `px` for
   its own sizes. `motion_scale::set` stretches every motion by a factor of 1
   or more, so that a window capture can catch an animation half way.

3. **`Host`.** What the controls draw in the host's own way: how opaque a
   card is, the surface a chrome color is drawn as, the border of cards and
   papers, an accent line across a card's top, the secondary and tertiary
   accents, and the name and logo of a snackbar's header. Without a `Host`
   everything is plain: opaque surfaces, the theme's border, no accent line,
   the theme's link and primary colors, and a header with only a close
   button.

   ```rust
   gpui_mui::Host {
       name: Some("My App".into()),
       logo: Some("logo/app.png".into()),
       ..gpui_mui::Host::DEFAULT
   }
   .set(cx);
   ```

Colors always come from the active gpui-kit theme.

# Hunt list for the 30-minute bug hunt

The conditions under which a CodeLore bug appeared before, or would have. The hunter crosses
them with one charter per new or changed feature (see the clean-vm-test skill, `references\bug-hunt.md`).
Built on 2026-12-16 from the 207 `fix` commits of v0.1.0 to HEAD, `docs/releases`, `ROADMAP.md`
and the reports of `report\vm-test-*`. "Case" is the case of `test-release.ps1` that covers the condition now;
"none" means a hunt step only. Hashes are those of the history after the 2026-12-15 rewrite.

## Conditions that found a bug

### Data: messy and large

| Condition | Found before | Try in the guest | Case |
|---|---|---|---|
| CRLF against LF: same files saved with CRLF | 0.6.1 `bc4e053`; 0.7.0 `ebedabd`, `e59cd4a` (a brief said STOP after a sync); 0.9.0 `3a862fc` (workflow file size with CRLF) | Save a repo's files with CRLF, sync, read a note's brief, submit, sync again: nothing behind | LE1, LE2, AE2 |
| A file with raw bytes or a very large file | 0.9.0 `ecf9527` (hashes of large files lost), `cdeb636` (size judged after encoding) | A 5 MB source file and a 20 MB workflow file in a repo; sync; no hang, notes keep their hashes | none |
| A path with spaces or a control character, a backtick, a line reference | 0.9.0 `f763078` (Sentry path cut at the space), `fa7d072`, `d9bc6dd`, `064fb7c`, `ff68ffa` | Repo folder `C:\Users\u\My Repos\`weird\` name`; open, sync, open a note, force an error report | partly: Sentry scrub case only |
| Non-ASCII titles and names, a title of 100+ bytes | 0.9.0 `1f14b10`, `3e0bd35`, `4ac1020` | Folder and file names with umlauts, CJK and an emoji; search for them; open from Home | none |
| Search ranking with many kinds of hit | 0.9.0 `637ae51`, `3454024`, `76a39d3`; after 0.9.0 `678d0f6` | Type a note's exact title, a typed path, a one-letter query, a 300-character query; the exact hit stays on top | SG1 (weak) |
| Dependencies that loop: glob cycles, modules that import each other, alias chains | 0.2.0 `0c7f0c8`; 0.9.0 `2db055c` (name resolution exploded), `5a4e41b`; 0.8.0 `177fda5` | A repo with `pub use a::*` in two modules that import each other; sync ends in seconds | none |
| A structure where everything reaches everything: a barrel that re-exports a whole package, tests that all import it | 0.9.0 `9608fc3` (the resolver searched every glob for each import: 570 s at 4,000 files); after 0.10.0 (the map of tests kept a path for each test and file: 5.5 GB of memory at 16,000 files) | Generate 8,000 or more files with one barrel and tests that import it; sync, and read the process's time and peak memory, not only its exit code; again at twice the size: both about double | SC1, SC4 |
| Facts a note states wrongly although the sync is clean: a manifest that names its root file, unit tests in files of their own, a method of another library with the name of one of the repository's, a trait imported as `_` | 0.11.1, found by note writers on a workspace of 264 crates (`de33c839`, `9aaeadf0`, `ed6e2a94`, `f40e31b8`) | Read the rule-written sections of ten notes of a real repository against the code: Source, Depends on, Used by, Tested by. The same for another language | WF1 |
| Shell, workflow and CI files with odd syntax: here-documents, subshells, case patterns, empty names, version queries | 0.9.0 `18335ee`, `3fd0af0`, `612b213`, `92bc6b3`, `59a42b7`, `8ecb844`, `aaa3d87` | A `.github/workflows` file with an empty `name:`, a nested here-document, 500 steps; sync, read the workflow note | none |
| A repository with no coverage report, no tests, no wiki yet, an empty list | 0.9.0 `0ca8e55` (red banner on an empty Coverage page); 0.5.0 `04d3137` | Open every page on a repo with nothing computed; no red banner | CV1 |
| Example paths and private items in notes read as dead code | 0.2.0 `b56820d`, `0cf9a81`; 0.8.0 `d41317d`, `15786d5`; 0.9.0 `b222974`, `76d85d3`; after 0.9.0 `50ab919` (a quoted example note path) | A note that quotes `src/gone.rs` or a fixture's `01-Core/x/Y.md` as an example; Code health must not flag it | none |
| A note, file or folder deleted or moved outside the app | 0.9.0 `2f3a124`, `c127ea1`, `548db2f`, `3851f74`; 0.3.0 `512307e` | Delete a source file and a note file while the app is open; click its row; no server error | HM1, HM2 (folders) |
| Worktrees of one repository | 0.6.0 `7efff7e`, `f4dae3c`, `2b49fb3`; 0.4.0 `c4ed5d6`; 0.9.0 `640bc48`; after 0.11.0 `8069f60f` (a worktree under `.claude\worktrees` was indexed as a second copy and doubled the wiki), `c581da91` (a worktree that is the only copy of its code stays) | `git worktree add` inside and beside the checkout; Home, search and the hook stay right; a sync names nothing of a worktree inside the checkout | WK1, WK2, EH6 |

### Data: versions of the wiki

| Condition | Found before | Try in the guest | Case |
|---|---|---|---|
| A wiki written by a newer CodeLore | 0.9.0 `8e8fa4d` (read it, refuse to change it); `vault` metadata `837d646` | Add an unknown field and a `suite` note kind to the vault; open, sync must refuse and leave files whole | NV1 |
| A wiki written by the previous version (old hash scheme, old queue) | 0.6.1 `bc4e053`; 0.7.0 `ebedabd`; 0.3.0 `46a4ed7` (migration); after 0.11.1 `40b0070b` (a new id for the same code: the note went to a namesake in another crate) | Install the previous release, make a wiki, update the app, sync: nothing reads as edited by hand | none |
| Files cut short or left half-written | after 0.9.0 `837d646` (metadata files cut short), `bc9d7b7` (a submit that could not be saved) | Kill the backend during a sync and during a submit; the next start reads a whole wiki | none |
| Notes of a writer run put back by an IDE update of the checkout | 0.7.0 run (59 notes read as edited by hand) | Restore `obsidian\` from a shelf without `notes.jsonl`; the app says what it found | none |

### Window, scale, drawing

| Condition | Found before | Try in the guest | Case |
|---|---|---|---|
| Narrowest window: toolbar, search hint, review buttons, tables | 0.4.0 `faac83b`; 0.5.0 `4ac5cda`, `f1842a0`; 0.8.0 `70c2363`; 0.9.0 `712014a`, `fefb192`, `62272ad` | Drag to the minimum width on each page; read every picture for cut-off and overlapping text | TB1, CH1, BG2 |
| A first window on a small screen, taskbar in the way | 0.1.0 `ce6011c`, `56d76b8` (title bar 4 px above the screen) | 1024x768 and 1600x900; first start; title bar and buttons all inside | W0 |
| 125 and 150 percent scaling | 0.9.0 `837b20b`, `b86cb54`, `57f6c1c` | Set 150 percent, open a note with a diagram, zoom in and out; sharp, not blank, same size | none |
| Diagrams: many, large, replaced while drawing, themed | 0.1.0 `d0d625c`; 0.3.0 `54ded2d`; 0.9.0 `c59d384`, `57f6c1c`, `837b20b`; after 0.9.0 `cefc3af` | A note with 30 Mermaid blocks and one of 5000 nodes; scroll, change theme, change zoom; graphics memory stays flat | DV1 |
| No graphics card; a small guest | 0.3.0 `8705491` (card offered where none); 0.6.0 `6f00c60` (page waited for input to draw); 0.4.0 `24d83bc` | Run on checkpoint "Clean" with 3072 MB; start argument `edit:<note>` draws without a key press | nogpu subset |
| Dark and light themes, popups and shadows | 0.8.1 `a33b672`, `5b7fd10`; 0.9.0 `0f9d1ad` | Every theme, each menu and the suggestion list open; found text visible | popular-themes |
| Long text where a control has little room: Settings help, labels, find card | after 0.9.0 `60f3b32`; 0.1.0 `2aba0c1`; 0.9.0 `cd4e115`, `043dbac`, `920d81c` | Settings at the narrowest width, read the longest help text | none |
| Every side pane open at once | 0.8.0 `00c8840` (a background effect that vanished) | Sidebar, details, find, review queue open together, narrow window | BG1 |

### Input and timing

| Condition | Found before | Try in the guest | Case |
|---|---|---|---|
| A shortcut while a text box has the focus; the first start with no project | 0.6.0 `0cdb3c6`, `b2300b0` | Ctrl+K, Ctrl+F, Ctrl+Tab in each text field, on a profile with no repository | HS3, FB1 |
| What the keyboard or find goes to is out of view: below the window, or past the edge of a code block or a table | 0.11.1, before its tag (Tab reached links that the page did not scroll to; find counted a match nobody saw) | Tab through a long list of links; find a word at the end of a long line of code and in the last column of a wide table | LK3, FB2 |
| What had the focus goes with its page: a followed link, a field or a menu of a page that was left | 0.11.0 `cccd6d84` (a project opened from Home); after 0.11.0, with GPUI Kit 1.1 (a link reached with Tab) | Follow a link by click and by Tab and Enter, leave Settings and Home from a field; Ctrl+K at once, with no click | HS4, LK2 |
| Tab order and type-ahead | 0.1.0 `e610298`; 0.9.0 `3c41cfb`, `a0b4240`, `0d53c38` | Tab through every page; the close button of a tab is not a stop | none |
| Right-click, press on the title bar, hover then open a menu | 0.5.0 `da402a1`; 0.8.1 `431a6cf`, `7bdc8cb` | Right-click a row then left-click elsewhere; press on the title bar and drag; hover Open recent, open it | HM3, HM4 |
| Find card: Escape, scroll above the start, position | 0.9.0 `986dce5`, `ee097ca`, `f05ae1f` | Find with a match at the first line and the last; Escape twice; resize while open | FB1, GS9 |
| Many writers at once: note-writer agents, claims, one submit that names several files | 0.4.0 `414a5e8`, `5e2d371`, `8179805`; 0.9.0 `4b09bbf`, `0a4d116`, `b97d4cc`; after 0.11.0 `944c39a0`, `376b7cfd` (GitHub issue 36: the lookup before every tool call waited behind every submitted note, and clients took the backend for dead) | Two agents list, claim and submit overlapping notes; no note stays waiting or claimed. 32 writers on a wiki of several hundred waiting notes (`guest\writer-load.ps1`): no connection error or 5xx, the project lookup stays quick, the app keeps its backend | EH, AE2, MW1 |
| A client that leaves before its answer | 0.8.1 `3477147`; 0.4.0 `777dd03` | Start the MCP bridge, close its input at once; no error report, only a warning | ER1, ER9 |
| A sync that someone else starts while the app shows the repository: an agent through the MCP bridge, `codelore update` on the command line, a `git pull` that brings `obsidian\` | after 0.9.1 `dc9285b`, `5c952f8` (the sidebar offered 334 removed notes for three hours; each click said "not found") | With the app open on a repo, delete a workflow file and sync from the command line, then delete another and sync through the bridge; within 10 seconds the sidebar and the palette no longer offer either note | SY1 (bridge), SY2 (command line) |
| A file deleted while a sync reads the repository | after 0.9.1 `323e1ad`, Sentry CODEWIKI-Q (the update failed with an I/O error on the deleted file) | Start a sync of a large repo and delete files it listed while it runs; the sync ends and their notes go | SC2 |
| A listed file that became something else while a sync reads the repository: a folder of the same name, a locked file | 0.10.0's first candidate (the hunt of 2026-12-18: `Access is denied. (os error 5)` failed the update when a folder took a file's name) | Start a sync of a large repo; replace files it listed by folders of their names: the sync ends. Hold a file open for one program alone: the sync fails and says which file | SC3 |
| The pointer reaches a title bar button from outside the window and leaves the same way; the window is hidden to the tray under the pointer | open since before 0.9.1, seen 2026-12-18: the button stays lit, and the X is drawn faint after close-to-tray and a show from the tray, until the pointer comes into the window (the windowing library's leave from the caption area; ROADMAP, Known issues) | Glide from above the window onto X and back up; click X, show from the tray with the pointer on the desktop | none |
| An error line above the page that a later event answers | 0.10.0's first candidate (the hunt of 2026-12-18: 'not found ... A sync will update the wiki' stayed after the sync) | Delete a note's file by hand, click its row, then sync from outside: the line goes with the list that is read again | none (by hand) |
| The same notice twice, a news item that waits a minute | 0.4.0 `18e1672`, `0ac861a`, `2c2de14` | Two proposals replaced while the window is hidden; each is told once, at once | RV1, RV3, NW1 |

### Windows and processes

| Condition | Found before | Try in the guest | Case |
|---|---|---|---|
| Close window, Alt+F4, the tray icon, Explorer restarts | 0.2.0 `a6095ac` (icon lost after Alt+F4) | Alt+F4 after the tray menu; kill `explorer.exe`; the icon returns | TR6, TR7 |
| Started by Windows at sign-in; after a restart | 0.8.0 `783c867` (an error report at every sign-in) | Turn on the start with Windows, restart the guest, read the log and Sentry | AS1-AS3, I1 |
| A backend that stops, hangs or never listened; two backends racing | 0.4.0 `b41b823`, `c8c1a8c`, `c9573c0`, `6513b21`, `777dd03`; 0.1.0 `c59dc23`, `52ed0ef`; 0.2.0 `46a4ed7` | Kill `codelore.exe` with a window open; kill it during a sync; start two apps together | RC1 |
| A busy machine: the backend is alive and answers nothing for seconds, or for minutes (a scan, a starved CPU, memory pressure) | the installed app of 2026-12-19 (a backend taken for dead, a second one started, the first never stopped; fixed in 0.11.0) | Suspend `codelore serve` with `NtSuspendProcess` for 10 s and for 200 s (`guest\suspend.ps1`); one backend after the first, and after the second a replacement that starts only once the old one is gone; Quit leaves none | BK1, BK2, BK3 |
| A second copy; a debug build beside the installed one | 0.4.0 `1780af4`; 0.3.0 `208f4f0`; 0.9.0 `8b1a33c` | Start the app twice; start a build from another folder; one backend, one tray icon | C4 (install only) |
| Update: a scanner holds a file, the old app still ends, a second setup runs | 0.1.0 `fba19aa`, `c005493`, `062b934`; 0.3.1 `234bdf3`, `fd09be4`, `71159ca`, `8dd9469`, `271f966` | Update while a second copy runs; hold `update.journal` open from a script; look for `.old` files; uninstall next to a user's `*.old???` folder | U2, U3 |
| An update from an old install under the old names: the app, the shortcut, the autostart entry, the data folders and the Apps entry all move to the new name, and a repository's old `.codewiki` wiki is still read | 0.11.0 (the rename of CodeWiki to CodeLore, 2026-12-19; no bug yet, the first try of the move) | Install 0.10.0 with the autostart on, register a repository, update through its own updater and, apart, over it with the new setup; look for a second `CodeWiki` shortcut, Run value, data folder or Apps entry; uninstall; open an old wiki and run `codelore migrate-vault` | RB1, RB2, RB3, RB4, RB5 |
| No git on the machine | 0.2.0 `22098f1` (plugin install needed git) | Install the plugin on checkpoint "Clean", no Git for Windows; generate a wiki | D2 |
| No network, a proxy that never answers, a model server that lists no model | 0.3.0 `c71fc81`, `904e622`, `fe4b1de`, `71cdb6d`, `3997dbe` | Cut the network; open Settings and the models page; point an embedder at a stand-in that returns 400 for long text | embed cases |
| Idle for a long time; after sleep | 0.4.0 `663aca1` (embedding retry only with the window shown); P2 | Leave the app 20 minutes with the window hidden; sleep itself is not tried on the host, so pause the guest instead | P2 (no sleep case) |
| The processor busy for minutes while the app is idle in the tray or behind another window | after 0.11.2 (the idle app had idle priority and got no time: a folder handed to it waited two minutes, the window hung) | Keep every core busy at normal priority from a script, hide the window, wait, then start the app with a folder, click the tray icon, bring the window back: each answers within a second or two | EF1 to EF3 (the priority only) |
| The screens change, or the only one is turned off, while the window is minimized; a second screen is unplugged with the window on it | after 0.11.2 (GPUI 0.3.0 stopped drawing the window for good, the last picture stayed; the window lay at -32000, -32000 and no click brought it back) | Minimize the window, change the resolution twice, restore it: the page answers a click with a new picture. Move the window beside the screen from a script, open the app from the tray: it is on the screen. The same with a maximized window, and with a minimized one restored from the taskbar | LW1 (the lost window only) |
| Folders kept from coding agents, relative or drive-relative entries, bare words as repo names | 0.3.1 `708e31f`, `cb34a7f`, `0d62008`, `466e6ab`, `51d8375`, `6197911`, `990a8bd` | Write `repos.txt` with `D:`, `..\x`, a UNC path and a twin name; the app refuses, the bridge answers | CC9, IS7, MC2 |

## Siblings: conditions no bug has hit yet

- A byte-order mark in a source file, a note, `repos.txt` or `auto-explain.txt` (next to the CRLF bugs).
- Mixed LF and CRLF inside one file; a lone CR; a file without a final newline.
- A repo path with a trailing dot, a junction, a subst drive, a UNC share, a path over 260 characters.
- A repo with 20,000 files and a 200 MB vault: the first sync, a second sync, search, Home.
- A symlink or junction loop inside a repo.
- A file changed while a sync reads it; the same note edited in Obsidian and by an agent at once.
- Two Windows users on the guest; one running the app, the other installing.
- A system language other than English, a decimal comma, a non-Latin user name in `%LOCALAPPDATA%`.
- Dark mode set by Windows against the app's own theme; high contrast; reduced motion.
- Resolution change, monitor unplugged, a window left on a screen that is gone, minimized at close.
- 200 percent scaling, a 4K guest, a 800x600 guest.
- Windows sleep and hibernate with the app open (the tray, the backend's port, the update check).
- A full disk, a read-only `obsidian\` folder, a vault on a network share, an antivirus lock on the index.
- The previous version's index and vault under the new app, and the new version's under the old one.
- A very long note title, a note with 5000 lines, a table with 200 columns, an image that fails to decode.
- A clock that jumps back; the once-a-day update check on the day boundary.

## Messy fixtures the hunt needs

`test-release.ps1` writes fixtures as text (`ConvertFrom-FixtureText`, `Get-FixtureWriter`, about line 5190) and
copies `cl-core` (232 documents) and CRLF copies of it. Greps of 2026-12-16 found no case fixture for the rest.

| Fixture | Made by the scripts today |
|---|---|
| CRLF repository (LE1, LE2, AE2) | yes |
| Small demo repos with notes and languages (`notesDemoText`, `langDemoText`) | yes |
| A copy of a real crate, `cl-core` | yes |
| Repo folder with spaces, a backtick, non-ASCII or 260+ characters | no |
| Byte-order mark, mixed endings, no final newline | no |
| Large repository (10,000+ files) and one very large source file | partly: SC4 generates 8,000 source files and 2,000 tests in the guest; on the host `scripts\sync-scale.ps1` syncs 13 generated shapes (TypeScript, Rust, Python, Go, C, C#, Java) at 1,000 to 4,000 files and judges how time and memory grow; no very large file |
| Newer-wiki vault (NV1 writes its own) | partly |
| Previous release's wiki and index | no |
| Workflow files with here-documents, subshells, empty names | no |
| Module cycles and glob re-exports | no |
| Note with 30 diagrams, with a diagram of 5000 nodes | no |
| A worktree beside and inside the checkout | yes (WK1; WK2 writes one as files, without git) |
| Three plain workflow files, one deleted, then synced by the bridge or the command line (SY1, SY2: `$syFixtureText`) | yes |
| A repository whose scan takes long, with a last folder deleted while it reads, or its files replaced by folders of their names (SC2, SC3: `guest\scan-race.ps1`, sizes at the top of the case) | yes |

Write each as a generator in `scripts\vm\guest\` and copy it with `Copy-ToGuest`, so a case can reuse it.

## After a hunt

Add a line for each find: the condition, the version and fix commit, the case. Add its siblings in the same edit.

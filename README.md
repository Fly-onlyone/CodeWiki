<p align="center"><img src="crates/codelore-app/resources/codelore.png" width="128" alt="CodeLore logo"></p>

# CodeLore

A native Windows app and a Rust backend that write and maintain a wiki for a codebase, for both people and coding agents.

**[User guide](https://fly-3.gitbook.io/codewiki/)**: install, your first wiki, the app, coding agents, the command line and troubleshooting.

The wiki is an Obsidian vault of Markdown notes at `<repo>/obsidian/`. It lives in the repository, so it is versioned with the code and readable without CodeLore.

> Status: version 0.11.3. See `ROADMAP.md` for what is verified and what is not.

## Contents

- [What it does](#what-it-does)
- [Parts](#parts)
- [Coming from CodeWiki](#coming-from-codewiki)
- [Install](#install)
  - [Updates](#updates)
  - [The tray](#the-tray)
- [Use](#use)
  - [How a note is written](#how-a-note-is-written)
  - [The list of features](#the-list-of-features)
  - [Search](#search)
  - [Saved settings](#saved-settings)
  - [Error reports](#error-reports)
  - [Claude Code plugin](#claude-code-plugin)
  - [Codex plugin](#codex-plugin)
  - [Keep coding agents out of a folder](#keep-coding-agents-out-of-a-folder)
  - [Docker](#docker)
  - [GitHub Action](#github-action)
- [The gpui-mui crate](#the-gpui-mui-crate)
- [Develop](#develop)
  - [Test a package in a clean Windows](#test-a-package-in-a-clean-windows)
- [License](#license)

## What it does

- **Writes the wiki.** Parses the repository, builds a dependency graph, and writes notes for packages, modules, key types, startup flows, external integrations, patterns, operations, the tests and the GitHub Actions workflows, with Mermaid diagrams. Your coding agent then explains each note and adds pictures to it. With auto explaining on (Settings → Repositories), Claude Code with the plugin explains waiting notes in the background when a session starts, 20 by default, or as many as you choose, up to all of them; "To explain (N)" in the toolbar lists the notes that still wait.
- **Says what the software does.** Your coding agent writes a list of 5 to 20 features in plain words, for somebody who has never seen the code, and says which notes belong to each. The app opens with it, and a sync writes one note for each feature. See [The list of features](#the-list-of-features).
- **Works for any language.** A repository in a language CodeLore has no parser for still gets a wiki: its folders and files, mapped at file level, until a parser for that language exists.
- **Keeps it current.** After new commits it rewrites only the notes whose source changed.
- **Protects your edits.** A note you edited is never overwritten. Proposed changes wait in a review queue until you approve or reject them. When the code a note describes is deleted, a note with written work goes only where git can bring it back, and notes you wrote yourself only after you approve. The Review page shows the queue beside the open proposal; you can select several (click, Ctrl, Shift or the checkboxes) and approve or reject them in one step.
- **Answers agents.** An MCP server gives Claude Code and other agents the wiki, symbol detail, search, risk and impact analysis.
- **Analyses the code.** Hotspots, ownership, change coupling, blast radius, dead code, documentation drift, file health, test impact, coverage gaps, security patterns, refactoring suggestions, decision records and API contracts.

Symbols are extracted for Rust, Python, TypeScript, JavaScript, Java, Kotlin, C#, Go, C and C++. Source in any other language (Swift, Ruby, PHP, shell, SQL, HTML, CSS, XAML and the like, named from the file extension) is mapped at file level: a note for each project folder and each folder that holds three or more of its files, with the files, their language and their size in lines, and no symbols, imports or call links. Your coding agent explains those notes from the files themselves. Other files are indexed by path.

A C# project is a unit of its own, found from its `.csproj`: its namespaces are modules, its types, methods and constants are symbols, `using` lines and calls are links, `Program.Main` or a file of top-level statements is its entry point, and `ProjectReference` lines are its dependencies. Partial types are one type. Test projects and files with `[Fact]`, `[Theory]`, `[Test]` or `[TestMethod]` are told from the sources. Avalonia `.axaml` files stay mapped at file level. Which tests a change can reach (`get_impacted_tests`, `codelore impacted-tests`, the Tests page) works for Rust, with `cargo test` commands, for C#, with `dotnet test` commands that name the test classes when the project runs under VSTest, for Go, with `go test` commands that name the tests, for Java and Kotlin, with `./gradlew :module:test --tests "pkg.Class"` or `mvn -pl module test -Dtest=Class` commands that name the test classes, for C and C++, with `ctest --test-dir build -R '<tests>'` or the test executable and its framework's filter, for Python, with `pytest tests/test_x.py::test_a` node ids or `python -m unittest pkg.mod.Class.test_m` (behind `uv run`, `poetry run`, `pdm run` or `hatch run` when the project's files say so), and for TypeScript and JavaScript, with the package's own runner (`vitest`, `jest`, `mocha`, `playwright`, `ava`, `node --test` or `bun test`) through its package manager, such as `pnpm --filter web exec vitest run src/app.test.ts`: every language CodeLore maps. Security patterns and API contracts are read from Rust alone.

A Go module is a unit of its own, found from its `go.mod` and named from its module path; every package below it, the `cmd` folders of its programs included, is a module of the unit, named by the import path that finds it. Functions, methods (a method belongs to its receiver's type, pointer or value), structs, interfaces, defined types, constants and package variables are symbols; a name that starts with a capital letter is public. Imports, calls through an import name, and embedding are links; embedding a type, and `var _ Iface = (*T)(nil)`, are how a type "implements" another. `func main()` of a `package main` is an entry point, and a module with several (`cmd/a`, `cmd/b`) gets a startup flow for each one that calls into other parts of the code, three at most. Dependencies between modules come from `require` and `replace` lines that name another module of the repository, else from imports; a `go.work` that lists a module is one of its build files. `vendor/` (when it holds `modules.txt`) is left out, `testdata` and `_test.go` files are test code, and a file marked `// Code generated ... DO NOT EDIT.` is read like any other but has no notes of its own. A test is a `TestXxx`, `BenchmarkXxx`, `FuzzXxx` or `ExampleXxx` function of a `_test.go` file; a change reaches every test of the packages it touches, and the command is `go test ./pkg -run '^(TestA|TestB)$'` (`-C <folder>` for a module below the root), the whole package when more than eight tests are impacted.

C and C++ are read together. A header and the source of its name are one module (`net/socket.h` and `net/socket.c`), a declaration and its definition are one symbol at the header, and `void Foo::bar() {}` is a method of `Foo` wherever `Foo` is declared. Functions, methods, structs, unions, enums and their enumerators, classes, typedefs and `using` aliases, global variables and constants, and `#define` constants and function-like macros are symbols (include guards are not); a class of pure virtual members is an interface; templates are one symbol each; `static` and anonymous namespaces are private. `#include "x.h"` is a link to the header when it is in the repository, and an include of a library the repository declares (`find_package`, `FetchContent_Declare`, `vcpkg.json`, `conanfile.txt`/`conanfile.py`) is an integration with its version; the platform's headers are neither. A CMake target is a unit with the files it lists (a header or source it does not list falls to the target of its folder), `target_link_libraries` between targets is a dependency, and without CMake a unit is a folder; other build systems are not read. `main` is an entry point. Tests are GoogleTest (`TEST`, `TEST_F`, `TEST_P`, `TYPED_TEST`), Catch2 and doctest (`TEST_CASE`, `SCENARIO`) and Boost.Test (`BOOST_AUTO_TEST_CASE`). A `.h` is C++ when it holds what only C++ has, or its source or folder is C++. Code in `third_party`, `vendor`, `external` and the like is not parsed beside the project's own. Macros the grammar cannot read (`FT_EXPORT( int )`) are set aside in a copy of the source, and a file with other constructs it cannot read still gives the symbols that stand.

TypeScript and JavaScript imports resolve the way the project's own tooling resolves them. `tsconfig.json` (or `jsconfig.json`), the nearest one above a file, gives `compilerOptions.paths` and `baseUrl` (comments and trailing commas are fine; an `extends` that names a file or a package in `node_modules` is followed, one that is not there is skipped), so `@/store/cart` is a link to that module, not a package from outside. A package that a workspace lists (`pnpm-workspace.yaml`, or `workspaces` in `package.json`) is its own unit, and importing it by name (`@acme/ui`) links to its entry (`exports`, `module`, `main`, `types`, else `index`); depending on it in `package.json` (`workspace:*` or a plain version) is a dependency between units, not an integration. Aliases a bundler defines (`vite.config.ts`, webpack) are code, and are not read. The package manager comes from the `packageManager` field of `package.json`, else the lock file (`pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, `package-lock.json`), else npm, and the commands in the operations note and in the impacted tests use it: `pnpm install --frozen-lockfile`, `yarn install --immutable` (Yarn 2 and later) or `--frozen-lockfile` (Yarn 1), `bun install --frozen-lockfile`, `npm ci`, with `pnpm --filter <name>`, `yarn workspace <name>`, `npm -w <name>` or `bun run --filter <name>` for one package of a workspace. An integration note's locked version is read from `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock` and `bun.lock`, in the formats the notes say, never from the binary `bun.lockb`.

Python names a module by where its import starts. A folder of `.py` files is part of the dotted path whether or not it has an `__init__.py`, below a root: the folder of `pyproject.toml`, `setup.py` or `setup.cfg`, a `src` folder under it, and what the build file declares (`[tool.setuptools.packages.find] where`, `package-dir`, `[tool.poetry] packages` with `from`, `[tool.hatch.build.targets.wheel]`). So a src-layout project with no `__init__.py` is one unit named by its project, `import app.services.x` links to that module, and `tests/` beside `src/` belongs to the same unit. A folder of loose scripts with no build file belongs to the repository's own unit, no longer to a unit for each folder. **What you see on the first sync after an update**: a repository where every folder has an `__init__.py` gets the notes it had. One with folders that had none can get fewer units and, where a project's folder or `src` becomes a root, shorter module names, so some notes change their id and path. A note whose subject keeps its name but now belongs to another unit moves to that unit's folder with all that was written in it. A note an agent explained keeps its words when its module is the only one of its kind and name that took its place; the sync reports it as moved and marks the explanation as behind, so an agent looks at it again. The notes of a unit that goes (one for each folder that now joins its project) are removed, which the sync's summary lists; nothing is deleted that has written work in it except as the sections on notes of code that is gone say.

Kotlin is read like Java and shares its packages: a `package` is a module whatever folder the file stands in, so a Java class and a Kotlin class of the same package are siblings and call each other. A Gradle or Maven module with both languages is one unit (`build.gradle`, `build.gradle.kts` or `pom.xml`), named for both in its note. Classes, data classes, sealed types, `object`s, enums and their entries, interfaces, type aliases, top-level functions and properties, extension functions and `const val` are symbols; a companion object's members belong to its class; imports (with `as` and `*`), calls (a call whose name is a type is a construction), supertypes and annotations are links, and `internal` is package-wide. `kotlin.*` and `java.*` are the platform, `kotlinx.*` a library, and a library's version is read from `implementation("g:a:v")` and from `libs.<alias>` in the version catalog `gradle/libs.versions.toml`. A top-level `fun main` or an `@JvmStatic fun main` is an entry point. A test is a method with `@Test`, `@ParameterizedTest`, `@RepeatedTest` or `@TestFactory` (JUnit, TestNG, `kotlin.test`) in `src/test` or a `src/<target>Test` source set, or a Kotest spec class. For Java and Kotlin together, the command that runs the impacted tests is one for each module: `./gradlew :app:test --tests "com.acme.AppTest"` (`gradle` when the repository has no wrapper) or `mvn -pl app test -Dtest=AppTest`, the whole module when more than eight classes are impacted. `build.gradle.kts` and `settings.gradle.kts` are build files; other `.kts` scripts are read as Kotlin.

CodeLore calls no language model, and writing the wiki needs no API key. It writes each note from the comments in your code and from which function calls which. What a note cannot get from the code alone, such as what a thing is for and how it works, your coding agent writes through the plugin, and CodeLore checks what the agent sends before it is saved. [How a note is written](#how-a-note-is-written) says who writes what.

## Parts

| Part | What it is |
|---|---|
| `codelore` | Command line tool and backend server (HTTP API, no web pages) |
| `codelore-app` | Desktop app for Windows 11, native Rust on GPUI |
| `codelore-mcp` | Small stdio program that connects coding agents to the backend |
| `gpui-mui` | The app's controls, a crate with its own repository, released on crates.io: [The gpui-mui crate](#the-gpui-mui-crate) |

The app and the MCP program start a local backend when none is running, or connect to one in Docker or on another machine.

## Coming from CodeWiki

CodeWiki is now CodeLore. An update from 0.10.x keeps your settings, repositories and indexes, and moves the Start Menu entry and the autostart entry. An upgraded installation keeps its folder `%LOCALAPPDATA%\Programs\CodeWiki`; a new one goes to `Programs\CodeLore`.

- **Claude Code plugin.** It renames itself to `codelore@codewiki` after `claude plugin marketplace update codewiki`. The marketplace keeps its name. A permission allow-list that names `mcp__plugin_codewiki_codewiki__*` needs the prefix `mcp__plugin_codelore_codelore__*`.
- **Codex plugin.** Reinstall it as `codelore@codewiki`.
- **Variables.** `CODEWIKI_*` variables still work; `CODELORE_*` wins when both are set.
- **Wikis.** An existing `.codewiki` wiki keeps working. `codelore migrate-vault` renames it to `.codelore`, but teammates on CodeWiki 0.10 or older cannot read a `.codelore` wiki.
- **Old program names.** `codewiki`, `codewiki-mcp` and `codewiki-app` start the CodeLore programs for now.

## Install

Requires Windows 11. Download `CodeLore-<version>-windows-x64-setup.exe` from the [latest release](https://github.com/Fly-onlyone/CodeWiki/releases/latest) and double-click it. It needs no administrator rights. The setup program is not signed, so Windows SmartScreen shows "Windows protected your PC": click "More info", then "Run anyway". The wizard shows Ready to Install, Preparing and Completing; "Start CodeLore" is checked on the last page.

It copies the programs and the plugins to `%LOCALAPPDATA%\Programs\CodeLore`, adds that folder to your user `PATH`, creates a Start Menu shortcut and adds an entry "CodeLore" to Settings → Apps. If something fails, it says why. The app started from the last page has the `PATH` from before the install: open a new terminal before you start a coding agent. To remove CodeLore, uninstall it in Settings → Apps. It asks whether to delete your data (`%LOCALAPPDATA%\CodeLore`: the search index, the logs and the list of repositories) and settings (`%APPDATA%\CodeLore`) as well. It keeps them unless you answer Yes, and the wiki notes in your repositories stay either way. A silent uninstall (`/VERYSILENT`) keeps them too, unless you add `/PURGEDATA`. A running CodeLore is closed for you. If a file in the install folder is in use by another program, the uninstall stops and keeps the entry: close that program and uninstall again. A terminal whose current folder is the install folder only leaves the empty folder behind: delete it afterwards.

The other way is the zip. Download `CodeLore-<version>-windows-x64.zip` from the same page; the `.sha256` file beside it holds its checksum. Unpack it and double-click `install.cmd`. It does the same, except for the Settings → Apps entry. `uninstall.cmd` in the install folder reverses it (use it only for an installation made from the zip); `uninstall.cmd -PurgeData` also deletes the index, the logs and the settings. Running the setup program over a zip installation works too.

To build both from source, with Rust 1.95 or newer and the MSVC toolchain:

```
pwsh scripts\package.ps1
```

It writes `dist\CodeLore-<version>-windows-x64.zip`, about 30 MB, and a byte-identical copy named `CodeWiki-<version>-windows-x64.zip`, which updaters of 0.10.x need. When Inno Setup 6 is installed, it also writes `dist\CodeLore-<version>-windows-x64-setup.exe`; `-NoSetup` skips that.

The `.cmd` files run `install.ps1` and `uninstall.ps1`, which Windows refuses to run directly unless scripts have been allowed. From a terminal, `powershell -ExecutionPolicy Bypass -File install.ps1` does the same.

### Updates

An installed app updates itself, whether it came from the setup program or from the zip. Once a day, while it runs, it asks GitHub for the latest release; when there is a newer one, the toolbar, Home and the tray menu show it. One click downloads the zip, checks it against its `.sha256` file, replaces the programs and restarts the app on the same repository. The version in the Settings → Apps entry is updated too, when there is one. Settings → Updates shows the version, checks on demand ("Check now") and turns the daily check off. Ctrl+K → "Check for updates" does the same.

The backend is stopped first and a new one starts with the new app. A coding agent's MCP bridge that is running keeps working and reaches the new backend on its next call; restarting the agent's session gives it the new bridge too. If anything goes wrong, the app says what and leaves the installation as it was. Pre-releases are never offered, and a copy that was only unpacked, or built from source, does not update itself.

### The tray

Closing the app's window does not end the app. CodeLore stays in the notification area (the tray) with its backend, so a coding agent's first call finds a backend that is already running.

While nobody uses it (the window hidden in the tray or minimized, or 30 seconds without the focus or the pointer), the app asks Windows to save power on its own process (EcoQoS), and its animations stand still. It wakes as soon as you come back to it. The backend keeps its full speed for coding agents.

- **Click the icon** to open the window again, as you left it.
- **Right-click the icon** for the menu: what CodeLore is doing, Open CodeLore, Update wiki now, Recent repositories, Settings, Check for updates and Quit.
- **The tooltip** names the open repository, says whether a wiki is being updated (by you, an agent or a git webhook) and whether an agent's MCP bridge called in the last five minutes.
- **Quit** ends the app and its backend. It is in the tray menu and in the palette (Ctrl+K → "Quit CodeLore").

Windows 11 puts a new icon behind the `^` arrow of the taskbar; drag it onto the taskbar to keep it in view. Starting CodeLore while it runs opens the window of the running app, on the folder you named if you named one.

Settings → Appearance → Startup → "Start with Windows" starts CodeLore in the tray when you sign in, with no window. It is off until you turn it on, and `uninstall.cmd` removes it.

## Use

In a repository:

```
codelore init          # index the code and write the wiki
codelore update        # after new commits
codelore status
codelore check         # findings for CI, among them code no test reaches; --format sarif or junit
```

`codelore --help` lists every command. Start `codelore-app` with a repository folder as its first argument, or from inside one. It opens on Home: "Open folder…" and the projects opened before, the latest first; each row ends with a × button, "Remove from list", which takes the project off the list (the open one closes); nothing on disk is deleted, and opening the folder again adds it back. A project whose folder is not found stays listed, with a Remove button. A search field above "Open folder…" filters the list of projects as you type: the first one left is highlighted, Up and Down move the highlight, Enter opens it and Escape clears the field. The "Open recent" button in the toolbar, after Back, lists up to 8 projects opened before, without the open one, and "Open folder…". With Settings → Appearance → Startup → "Open the last repository" on, the app starts on the repository it opened last, not on Home. A repository with a list of features opens on what the software does, one card for each feature; any other on its wiki map. Ctrl+K opens the command palette. The search box lists matching notes, symbols and files as you type: the arrow keys and Enter open one, and Enter with none chosen shows every hit. A note that an agent explained shows its pictures inside the sections they explain: boxes joined by arrows, and marked key points. "Agent view" in the toolbar shows the note as a coding agent reads it. The outline in the details pane lists the note's `##` headings: a click glides the note to that heading, and the entry of the section you are reading is lit. While you edit a note, the outline follows the editor's preview. The details pane scrolls when its content is longer than the window. Ctrl+B hides or shows the sidebar and Ctrl+Alt+B the details pane. Ctrl+wheel, Ctrl+= and Ctrl+- zoom the whole window in and out, and Ctrl+0 goes back to 100%; Settings → Appearance → Zoom sets the level, and the app keeps it. Settings → Keyboard lists every shortcut. A click on a diagram in a note opens it over the window, where the wheel zooms it and a drag moves it. Controls follow Material UI and move on springs; reports are pages of tiles, tables and cards. Behind the glass, beside the page, a sky of notes and links drifts in the theme's colors; light runs along the links, more often while a wiki is being written, and the nodes near the pointer brighten. It stands still when the window is not in front or animations are off, and Settings → Appearance → "Background graph" turns it off. Settings fills the window and has a category for each kind of setting: the theme and animations (by default the app follows the Windows animation setting), semantic search, the backend, repositories, updates, the keyboard shortcuts and diagnostics. It opens from the "Settings" row at the foot of the sidebar and of Home, with Ctrl+, , or from the palette.

The sidebar lists the wiki's notes by feature or by folder, and the switch under the repository's name changes between the two. Until you use it, a repository with a list of features shows them and any other shows its folders; what you choose then holds for every repository. A click on a feature opens its page: what happens in the code step by step, its parts, and the names you will meet there. In both views Behind The Scenes, at the end, holds tests, examples and tools, and by feature also everything that no feature holds. The search icon beside the repository's name shows a "Filter notes" field: type in it to leave only the notes whose name holds the text, or whose folder has a word that starts with it. The found letters are marked, Up and Down move through the notes, Enter opens one, and Escape or the icon empties the field and hides it. Click elsewhere and the field folds away but the filter stays: the icon stays lit, and a click on it brings the field back. The two buttons after the icon collapse or expand every folder. The app remembers which folders were open, for each repository; Settings → Appearance → Sidebar → "Remember which folders are collapsed" turns that off. Ctrl+F finds text in the open note, in a small card at the top right corner that floats over the note: every match is marked and counted, Enter goes to the next and Shift+Enter to the one before, and Escape closes the card. While you edit a note, Ctrl+F in the editor searches its source instead, and "Find in note" in the palette searches the preview.

The Coverage report reads an LCOV or Cobertura file. With no report in the repository, the page lists the places where CodeLore looks and names `codelore coverage --report <file>`, which imports a report kept elsewhere. A wiki written by a newer CodeLore than yours is read, never changed: the notes it understands open, and a change is refused until you update CodeLore.

Closing the app also stops the local backend it used; one named by `CODELORE_URL` is left running. The app, the backend and the MCP bridge write their logs to `%LOCALAPPDATA%\CodeLore\logs` (`app.log`, `backend.log`, `mcp.log`). "Open logs folder", in the palette or in Settings, shows them in Explorer. Attach them to a bug report; they name the folders you open. For more in `app.log`, choose a level in Settings → Diagnostics; `CODELORE_LOG=debug` does the same for any of the programs and wins over that choice. Set `CODELORE_LOG_DIR` to write the logs elsewhere.

### How a note is written

Two writers write a note, and each has its own sections.

- **CodeLore's own rules** always run. They read your code and never guess. They cost nothing and give the same note on every run. They copy what your comments say, and they list which function calls which. They write the facts: where the thing is, its items, what it depends on, who uses it.
- **Your coding agent** writes the explanation: what the thing is for, how it works, what can go wrong. In Claude Code with the [plugin](#claude-code-plugin), run `/codelore:write-notes`. The agent reads the note's source files, writes its sections and sends them. It never sends a whole note, so it cannot change a fact. CodeLore itself calls no language model.

So a wiki that no agent has explained is complete, and it is as good as the comments in your code. To get better notes without an agent, write comments. A `//!` comment at the top of a Rust module (a docstring in Python, a `/** */` comment in TypeScript or Java) says what the module is for. A `///` comment above a function says what it does; so does an XML `<summary>` comment in C#. The wiki copies both whole.

A note about a module, a package of your own or a type has these sections:

| Section | What it holds | Who writes it |
|---|---|---|
| Summary, the line under the title | What the thing is for, in one sentence | Rules: the first sentence of its comment |
| What it does | The purpose, and what a user of the program sees of it | The agent. Until then, rules: the rest of the comment |
| Source | The file | Rules: the index |
| How it works | The path from a cause to its result, with conditions and error paths | The agent. Until then, rules: numbered steps of which function calls which |
| Items | Each function, type and constant, with its signature | Rules: the item's comment. For an item with no comment: what the code says of it, such as "private function, returns `String`; called by `enabled`" |
| Depends on, Used by | The notes on either side | Rules: the index |
| Tested by | The tests inside the code and in a file beside it, the suites and test files that reach the code, the commands that run them; or that no test does | Rules: the test map |
| What the tests protect | What the tests check of this code, and what they leave out. Only in a note that a test reaches | The agent |
| Gotchas | What a maintainer could get wrong | The agent, or you |

Other kinds of note divide the same way. In an integration note the agent writes What it does, Wire-up, Auth mode and Gotchas; in a flow or operations note, How it works and Gotchas, under the diagram or the commands that rules write; in a pattern note, Why and Don't. A suite note, written for each folder of tests (and for a test file of 40 or more tests that stands beside others), lists its test files and their tests and the notes they protect; the agent writes What it protects, How it works and Gotchas. The operations note Testing says how the tests run and which source files none reaches. A workflow note, written for each file in `.github/workflows`, lists the events that start the workflow and its jobs with their steps, and links the code and scripts they point at; the agent writes What it checks, When it fails and Run it locally. The operations note From Push to Release draws the events and the workflows they start, and the agent explains the path from a push to a release.

Three things to know when you read one:

- **"Calls are listed in the order of the source."** The steps that rules write under How it works name calls in the order they stand in the file. The rules do not see an `if` or a loop, so "`set` calls `write`, then `remove`" can mean "one or the other". The agent's explanation says which; so does the code.
- **Not every call is found.** A call through a value whose type the index cannot tell, such as a trait object or a callback, is left out and never guessed.
- **A long list stops at 20 items** and says how many it leaves out. A private item with no comment that plays no part in the steps is left out first.

A note about a package from outside the repository (an integration) says what the package is, which names each module takes from it, and which version and features each build file asks for. What the package is stands in no file of your repository. CodeLore reads it from files a build left on the machine (cargo's download cache, `node_modules`), never from the network, and keeps it in `obsidian/.codelore/packages.json`, so that the note reads the same on a machine that has not built the code. For a Python or Java package it knows the version only. For a package of a JavaScript or TypeScript project it reads the locked version from the lock file of the project's package manager and the description from the `node_modules` of the package's folder or of the root (a pnpm link is read through). For a C# package it reads the version from the `.csproj` or `Directory.Packages.props`, the locked one from `packages.lock.json`, and the description from the `.nuspec` NuGet unpacked into `~/.nuget/packages`. For a Go module it reads the version from the `require` line of `go.mod` (marked when it is `// indirect` or a `replace` sends it elsewhere) and the locked one from `go.sum`; it knows no description.

**Pictures.** The agent may give a section a picture: a row of numbered boxes joined by arrows that shows what happens from a cause to its result, and marked key points or warnings. The app draws it inside the section it explains. A picture is a short text kept beside the note, in `<Note>.openui`; the note's Markdown stays as it is, and Obsidian shows the note without the picture. A note has at most four pictures, and a note no agent has explained has none: rules cannot tell what a thing is for, so they draw nothing.

**When the code changes.** `codelore update` writes the facts of an explained note anew and keeps the agent's sections and pictures as they are. The explanation was written from the files as they were, so the note is marked: its explanation may be behind. The app says so in the note's details, and such notes come first when an agent asks what waits. A note that a test reaches, whose explanation has no What the tests protect, waits last. A test file that reaches the code of a note with that section written, and that the explanation was not written from, marks the note the same way. `/codelore:write-notes changed` writes the notes about the files that changed. After a code change of its own, Claude writes the notes about the files it changed, at most three, without being asked.

**Auto explaining.** It is on by default. When a session starts fresh (startup, resume or `/clear`), the briefing tells the agent to explain the waiting notes by itself: Claude Code starts the `codelore:note-writer` agent in the background on Sonnet when you send your first message, and Codex uses its `write-notes` skill after your first request. It writes 20 notes per session by default, stale ones first, so it uses your allowance; "Notes per session" under the switch sets 5, 10, 20, 50, 100 or Unlimited. One note-writer writes at most 20, so Claude Code starts one for each 20 notes, at most eight at a time, and Codex lists 20 at a time until it has written them all. A session in a linked git worktree is not asked, and neither is a folder you keep from coding agents. The hook leaves the order out when the host reports plan mode; the order itself tells the agent to skip it in plan mode. Several sessions at once get different notes: a listed note is lent to one agent for 30 minutes. Auto explaining also keeps the wiki up with the code. Which notes are behind, and which describe code that is gone, is only found by a sync, so a wiki that is behind `HEAD` with no note waiting yet gets a sync: at the start of a fresh session (Claude Code starts one note-writer that syncs first; Codex calls `sync_wiki` after your first request), and in Claude Code at the end of a turn in which code was committed. Turn it off in Settings → Repositories → "Auto explaining". The toolbar shows "To explain (N)" while notes wait; it opens the Waiting notes page, which lists them. The count follows updates the app's backend runs; one run on the command line or an edit in Obsidian shows after the next change or after you reopen the repository.

**What CodeLore checks.** A submission is refused, with every fault named, when a section is not one of the agent's, holds a `#` or `##` heading or more than 300 words, links to a note that does not exist, or breaks the house style; when a picture uses a component that does not exist or is too large; or when the note or its code changed since the agent read it.

**What a coding agent gets.** The MCP tool `read_note` gives an agent a note without its pictures. While How it works is only the list of calls that rules write, it is left out too: the agent reads the calls in the code it is about to edit. Once an agent explained that section, it is always included. `read_note` with `full: true` gives the whole text. In the app, "Agent view" in a note's toolbar shows the same.

**Your edits.** A note you change by hand is yours from then on. Neither CodeLore nor an agent writes over it. When its code changes, the new text waits as a proposal that you approve or reject; what an agent writes for it waits the same way, with its pictures. After a CodeLore update that changes how notes are written, the facts of every note you did not edit are written again; explanations stay.

**When code is deleted or moved.** A note describes something in the code. When that is gone, the note describes nothing, and CodeLore takes it out of the wiki without losing anything you or an agent wrote:

- A note nobody wrote in is deleted with its code.
- A note with an agent's explanation or your edits follows its code when that only moved: the note moves with it, keeps what was written, and waits for an agent to look again. Where it is not clear what moved where, nothing is carried over, and the sync says so.
- When the code is gone, a note with your edits is deleted only after the deletion is committed, and only if git holds the note as it is now, so `git` can always bring it back. A note an agent explained is not deleted then: it waits with the notes you wrote yourself (below). Until then it stays, marked "What it describes is gone from the repository", and counts as no note of the wiki.
- A note you wrote yourself is about the files it names in backticks, anywhere in its text. When none of them exists any more, CodeLore never deletes it by itself: all such notes wait in one proposal on the Review page. Untick the notes you want to keep, then approve; the others are deleted. A note you keep, or all of them if you reject, stays as history and is not proposed again. A note that still names a file that exists, or names no file at all, is left alone. When a file a note names was only moved, the path in the note is updated.
- Links to a deleted note become plain words in the notes that stay, and a picture or other attachment only deleted notes showed goes with them.
- An agent's explanation keeps its note for as long as its code exists, even when other code becomes more important than it.

Without git, nothing that holds written work is ever deleted.

**Git worktrees.** A linked git worktree, such as the ones a coding agent makes for a task, gets its answers from CodeLore like any folder. It is not listed as a project on Home, so Home's search does not find it: the row of its repository says how many worktrees it has. While you have a worktree open, Home lists it, with the repository it belongs to. When a worktree's folder is removed, CodeLore forgets it and deletes its index. A worktree inside the repository's own folder, as under `.claude/worktrees/`, is not read as a second copy of the code when the repository is synced.

### The list of features

The notes follow the code: a package, a module, a type. The list of features follows the person who uses the software. It has 5 to 20 features, each with a name in plain words, one sentence, an icon, the notes that belong to it, its parts, 2 to 8 steps through the code for the most common thing a user does with it, and the features close to it. What is no feature, such as shared parts, the build and the tests, stands behind the scenes.

Your coding agent writes it, because no rule can tell from code what people use it for. In Claude Code run `/codelore:write-features`; in Codex ask for the list of features. The agent reads the packages with what each is for and the menu entries, commands and routes that CodeLore found in the code, and sends the whole list. CodeLore refuses it, with every fault named, when a name or a sentence holds a word of the code, when a member or a step names a note that does not exist, or when more than a tenth of the notes about code are in no feature. For a large repository of 2,500 notes that is about 20,000 tokens read and 5,000 written.

- **No note moves.** The next sync writes one note for each feature in `obsidian/Features/` and names the features in the home note. Every other note keeps its place.
- **It keeps up by itself.** A feature names folders of the wiki, so a new note finds its feature. What no feature holds is said after a sync and by `get_overview`.
- **Auto explaining writes it too.** A repository that has a wiki and no list gets one at the next fresh session, by the agent `codelore:feature-writer` in the background, or by Codex after your first request. Once more than a tenth of the notes about code are in no feature, the list is updated in the same way. With auto explaining off, the briefing only says that there is no list.
- **You can edit it.** The list is `obsidian/.codelore/features.json`, and it is committed with the wiki. Once you changed it, an agent's new list waits for you in the review queue.

### Search

Search combines full-text matching with vectors. `CODELORE_EMBED` selects where vectors come from: `local` (default: it matches word forms and needs no model), `lmstudio`, `ollama`, `llamacpp`, `lemonade`, `mistralrs`, `openai` or `none`. CodeLore runs no model of its own, does not install a server and does not download a model: you run the server, and CodeLore asks it for vectors. These embed text for search only: nothing writes notes with them. `CODELORE_EMBED=builtin`, and a saved choice of the built-in model from an earlier version, are no longer valid; see the end of this section.

Every server except Ollama is asked through the OpenAI-style route `POST /v1/embeddings`. A server needs a model: `CODELORE_EMBED_MODEL` names it, and Settings → Semantic search lists the models the running server offers, with the embedding ones first. Without a model, search stays full-text alone and the page says so.

| Embedder | Setting for its address (default) | Setting for its key | How to serve an embedding model | Devices on Windows | Port |
|---|---|---|---|---|---|
| `lmstudio` | `CODELORE_LMSTUDIO_URL` (`http://127.0.0.1:1234`) | `CODELORE_LMSTUDIO_KEY`, optional | Download an embedding model in LM Studio and start the server on the Developer tab | Processor or graphics card, by the runtime chosen in LM Studio's settings | 1234 |
| `ollama` | `OLLAMA_HOST` (`http://127.0.0.1:11434`) | none | `ollama pull embeddinggemma`, or another embedding model | Processor, NVIDIA (CUDA), AMD (ROCm) and Vulkan | 11434 |
| `llamacpp` | `CODELORE_LLAMACPP_URL` (`http://127.0.0.1:9931`) | `CODELORE_LLAMACPP_KEY`, optional | Load an embedding model (GGUF) in Llama for Windows, or start `llama-server` with one. For long texts, start `llama-server` with `-ub 2048 -b 2048`, or add those flags to the custom serve arguments of Llama for Windows | Processor, CUDA, Vulkan, HIP or SYCL, by the build of `llama-server` | 9931 |
| `lemonade` | `CODELORE_LEMONADE_URL` (`http://127.0.0.1:13305`) | `CODELORE_LEMONADE_KEY`, optional | Pull an embedding model in Lemonade, such as `nomic-embed-text-v1-GGUF` | Processor, graphics card, and the AMD NPU through FastFlowLM | 13305 |
| `mistralrs` | `CODELORE_MISTRALRS_URL` (`http://127.0.0.1:1234`) | none: the server has no key | `mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B` | Processor with the prebuilt program; CUDA needs a build from source | 1234 |
| `openai` | `OPENAI_BASE_URL` (`https://api.openai.com/v1`) | `OPENAI_API_KEY`, required | A service with an OpenAI-compatible embeddings route | Not on your machine | none |

On a Windows without the Microsoft Visual C++ Redistributable (a clean install has none), `llama-server`, Lemonade's own `llama-server` and mistral.rs do not start: Windows reports a missing DLL (exit code `0xC0000135`), and Lemonade answers "llama-server failed to start". Install the x64 redistributable from Microsoft (https://aka.ms/vs/17/release/vc_redist.x64.exe) first. LM Studio's command-line install (`irm https://lmstudio.ai/install.ps1 | iex`) can fail with "DirectoryNotFoundException" when the path of your `TEMP` folder is long: run it from a PowerShell where `$env:TEMP` and `$env:TMP` name a short folder such as `C:\t`. On the processor mistral.rs loads `Qwen/Qwen3-Embedding-0.6B` as F32, about 2.3 GB, and refuses when less is free ("This model does not fit on the devices" in older versions, "… needs N MiB …, but only M MiB is usable under the memory goal" in newer ones): add `--isq 8` to load it 8-bit. Ollama takes about two seconds for a request whose length in tokens it has not seen since it loaded the model, so with Ollama a search by meaning can take about two seconds; the other servers answered in under 100 ms. All of this was found in a clean Windows 11 on 2026-11-21 and 2026-11-22; how the servers compare there is in `ROADMAP.md` ("Embedding servers compared").

LM Studio and mistral.rs both use port 1234, and Llama for Windows and `llama-server` both use 9931: run one of each pair at a time, or give one another address. An address pasted with `/v1` at the end, as the servers show it, works like the bare address. A server that wants a key and gets none, or a wrong one, answers with an error that names the setting to fill in. The first request to a server may wait up to five minutes while it loads the model; later requests wait two minutes.

A text is cut at 8,000 characters. A batch that a server refuses as too long is sent once more with each text cut to 2,000 characters. Refused again, its texts are sent one at a time, and a text refused alone is sent once more cut to 400 characters; a text refused even then ends the job with the server's error. mistral.rs is asked to cut a long text itself.

Some models expect a short text in front of a query or a document: `embeddinggemma`, `qwen3-embedding`, `nomic-embed-text`, `mxbai-embed`, the `bge` v1.5 models and the `e5` models. CodeLore adds it for them, whichever server serves the model, and adds `+<name>` to the name its vectors are stored under, so vectors made with and without it are never compared.

After a change of embedder or model, search is full-text alone until the documents are embedded again. The backend does that in the background after every sync, on every platform, and the Settings page shows the progress with a Cancel button. A server that is down, or a model it does not know, ends the job with that error, shown as a warning; nothing retries by itself, and the next sync ("Sync now"), Test or `POST /v1/embed/reembed` tries once more. `GET /v1/embed/job` reads the job, `POST /v1/embed/reembed` starts one and `POST /v1/embed/cancel` stops it; a backend that listens beyond its own machine refuses all three.

**From the built-in model.** Earlier versions could download a model and run it themselves. That is gone, with its worker, its NVIDIA folder `cuda`, the command `codelore model` and `CODELORE_EMBED_DEVICE`. When the backend starts it moves a saved choice of the built-in model to `local`, forgets the model and the device, and deletes the downloaded models in the data folder `models`. An update removes an old `cuda` folder. Choose a server in Settings → Semantic search to search by meaning again. `CODELORE_EMBED=builtin` in the environment cannot be changed for you: search is full-text alone and the page says the built-in embedder was removed.

### Saved settings

The variables above need not be set before every start: the same settings can be chosen in the app, under Settings → Semantic search, and take effect at once. Its Test button sends the chosen embedder one small request and shows its answer or its error. A variable that is set wins over the saved value, and the page then shows the setting locked, with the variable's name.

The backend keeps them in `settings.json` in its data folder, so the command line and an agent's MCP bridge use them too. An API key is stored encrypted for your Windows user; the page shows only its last four characters, and nothing sends it back. Over HTTP, `GET /v1/settings` shows each setting and where its value comes from, `PUT /v1/settings` changes the saved ones, and `POST /v1/settings/test/embed` runs the test. A backend that listens beyond its own machine, as the one in Docker does, takes its settings from its variables only; the app shows them and cannot change them.

Earlier versions could call a language model themselves, through `CODELORE_LLM`, `CODELORE_MODEL`, `ANTHROPIC_API_KEY` or CLIProxyAPI. Those settings have no effect any more. The backend removes them from `settings.json` when it starts, the saved keys with them, and its log names a variable that is still set.

Two more switches are files in the data folder, not settings of the backend: Settings → Repositories → "Agents and the project list". "Agents may open new projects" (`agents-open.txt`, on by default) lets an agent's tool call add a folder to the project list, which its first call in a folder does, and lets `open_project` do it on purpose. Off, the CodeLore tools answer only in projects that are in your list, whether the agent names them by path, id or name; for any other folder, the agent folder included, they say that the folder is not a project and that you can open it in the app or turn the switch on. "Agents may close projects" (`agents-close.txt`, off by default) lets `close_project` remove a project from the list; nothing on disk is deleted either way. A missing file means the default; a file that is there but cannot be read, or says something else than `on` or `off`, counts as off for both. The bridge reads both files at every call, so a change takes effect without restarting the agent. With opening off, a `repo` that names a folder inside a listed project (the same git checkout, or neither a repository) is answered for that project, and a path that does not exist here is matched by name, as a remote backend's projects are; a linked git worktree of a listed project is a project of its own in the list, so it is refused until you open it, and the refusal says so. `close_project` refuses a name that two projects share and lists their ids and paths; the app keeps showing a project removed this way until it reloads its list.

Settings → Backend saves the address and token of a backend in Docker or on another machine, in place of `CODELORE_URL` and `CODELORE_TOKEN`. "Connect" checks that it answers and takes the token before anything is saved. The app and the MCP bridge on this machine then both use it. If it stops answering, the app says so and offers "Use local backend"; it never goes back to a local backend by itself.

### Error reports

CodeLore sends nothing about you or your code unless you ask it to. Settings → Diagnostics → "Send error reports" is off until you turn it on. Then a crash or an error of the app, the backend or the agents' bridge goes to the developer through [Sentry](https://sentry.io): what failed, where in the code, the versions of CodeLore and Windows, and the log lines just before it. Every file path is replaced by `<path>` before it leaves, and no report holds note text, a search query, a key or your computer's name. The log lines can name a repository, a note, or the address of a backend on another machine. Sentry keeps neither the network address a report came from nor the city and country of that address. Turning it off stops the reports at once; turning it on takes effect when each program next starts.

A developer can point a build at their own Sentry project with `SENTRY_DSN`; the switch then shows as set by that variable.

### Claude Code plugin

The plugin in `plugins/claude-code/` connects Claude Code to the wiki and the index, so that Claude reads what CodeLore knows about the code before it explores the code by hand, and writes the explanations of the notes and the list of features. It adds these.

**An MCP server.** The plugin runs `codelore-mcp`, which starts a local backend on first use, or uses the one at `CODELORE_URL`. It gives Claude 33 tools:

| Purpose | Tools |
|---|---|
| Orientation | `get_overview`, `get_architecture`, `get_workspace`, `list_repos` |
| Reading the code | `get_context`, `get_symbol`, `search_codebase`, `get_answer`, `read_note`, `get_dependency_path`, `get_why`, `list_decisions` |
| Before and after a change | `get_risk`, `get_change_risk`, `get_blast_radius`, `get_impacted_tests` |
| Code health | `get_hotspots`, `get_dead_code`, `get_health`, `get_coverage`, `get_security_findings`, `get_refactoring_plan`, `get_contracts` |
| Upkeep | `sync_wiki` |
| Project list | `open_project`, `close_project` |
| Writing notes | `list_waiting_notes`, `get_note_brief`, `submit_note` |
| Writing the list of features | `get_feature_brief`, `submit_features` |
| Reviewing proposals | `get_proposals`, `decide_proposal` |

`sync_wiki` follows the same rule as `codelore update`: a note a person edited is never overwritten, and the change waits in the review queue.

**Who decides proposals.** In Settings → Repositories you choose who decides the proposals that wait in the review queue. "Ask" (the default) leaves every decision to you. "Auto review" lets a coding agent in a fresh session approve the proposals it can check against the code and hold the others, with a reason, for you; it never rejects a proposal and never approves one that deletes notes, and the backend refuses such an approval from a reviewer whatever the agent says. A proposal it held is not reviewed again: the next session skips it, and it waits for you with the reason shown. "Approve everything" is dangerous: after each successful sync or agent submission CodeLore applies every pending proposal without review, deletions included, so the app asks you to confirm with "Turn on anyway". What it applied is reported as applied, not as waiting. Decisions made this way are recorded with who made them. On the command line, `codelore approve <id>` applies a proposal; for a proposal that deletes notes it deletes every note it lists, except those you name with `--keep <note path>` (repeat it for each note).

**The skill `write-notes`**, which is also the command `/codelore:write-notes`. With it Claude explains notes (see [How a note is written](#how-a-note-is-written)):

```
/codelore:write-notes                      the first 5 notes that wait
/codelore:write-notes waiting 12           the first 12
/codelore:write-notes 01-Core/cl-parse/    the waiting notes of one folder
/codelore:write-notes "Scan Module"        one note
/codelore:write-notes changed              the notes about the files you changed
```

For each note Claude reads its source files, writes the sections that are its own and sends them with `submit_note`. Writing notes uses your Claude usage allowance: a note is a few file reads and one or two tool calls, and a first pass over a large repository is several hundred notes. Write a folder at a time.

**The skill `write-features`**, which is also the command `/codelore:write-features`. With it Claude writes [the list of features](#the-list-of-features), or places the notes that are in none. Name what to change after the command, and the rest of the list stays.

**A session-start briefing.** When a session starts or resumes, and after `/clear` or compaction, a hook runs `codelore hook session-start`. Claude Code adds what it prints to Claude's context; it does not show in the chat. The briefing is four to six lines:

1. how many notes the wiki has, and its home note, `obsidian/_HOME.md`;
2. whether the wiki is up to date with `HEAD`. It is stale only when files a sync reads changed since the commit the wiki was written from, so committing the wiki itself, a file named in `.codeloreignore` or an editor's folder does not make it stale. Without git, the line says the wiki cannot be compared. When auto explaining is on, the session is fresh and no note waits yet, a stale line ends with the order to sync;
3. how many proposals wait for review;
4. how many notes wait for an explanation, when any does. The line states a count. It tells Claude to write notes when you ask, or for files it changed, and, when auto explaining is on and the session is fresh, to start the note-writer;
5. that the repository has no list of features, when it has none, and how to get one. When auto explaining is on and the session is fresh, the line orders the feature-writer instead, also when the list leaves out more than a tenth of the notes about code;
6. that `get_overview` and `get_context` answer from the wiki, and that Claude should call them before it explores the code by hand.

In a repository with no wiki yet, the briefing is two lines: there is no wiki, and `sync_wiki` writes one.

The hook reads the wiki's manifest, proposals and list of features, and asks git for `HEAD`. It does not start the backend, does not update the wiki and writes nothing in the repository. It looks in the project folder and the folders above it, so a session started in a subfolder still finds the wiki. On any error it prints nothing and exits with status 0, so it cannot fail a session.

**A check at the end of each turn.** A second hook runs `codelore hook stop` when Claude finishes a turn. With auto explaining on, it looks whether a commit made since left the wiki behind the code. If so, it holds Claude to one more step: call `sync_wiki` once, and start note-writers only if the sync says that notes wait. The sync is what finds the notes behind the code and removes the notes of code that is gone. One commit is asked for once, whatever comes of it; the commit is kept in the data folder (`hook-head`), never in the repository. Nothing is asked for changes that are not committed, for a commit of the wiki alone or of files CodeLore never reads, in plan mode, in a linked git worktree, or in a folder kept from coding agents. In every such case, and on any error, the hook prints nothing.

**A note when the work moves to another project.** A third hook runs `codelore hook tool-use` before each call of a file tool (Read, Edit, Write, NotebookEdit), a search tool (Grep, Glob) or a shell (Bash, PowerShell). When the call works in another project that has a wiki than the one the session started in, Claude is told so once: which project it is, the facts of its briefing (how many notes, whether the wiki is current) and that the CodeLore tools answer for it when called with `repo` set to its folder. The text is facts, never an order, because that project is not the session's. The place is the file the call names, or the folder it runs in for a shell command (commands are not read). Once means once for each agent of the session: a subagent is told on its own, since it has a context of its own. It prints nothing for a place in the session's own project, in the main checkout of the linked worktree the session works in, on another machine (a `\\host\share` path), in a vault that holds no notes yet, a folder without a wiki, a folder kept from coding agents, a linked git worktree, a project it already told about, or on any error; it reads no index and starts no backend, and only the last two checks call git. The state is `hook-briefed\<session id>.json` in the data folder (the 50 newest sessions). This note is Claude Code only.

**A file's facts before an edit.** The same hook speaks about the project the session works in, in Claude Code and in Codex, when that project has a wiki. At an agent's first edit of a file (Claude Code `Edit`, `Write`, `NotebookEdit`; Codex `apply_patch`) it adds a card from the wiki note that cites the whole file (a note of the whole file before one of some of its symbols): what the file does, the gotchas, the tests, who imports it (when a CodeLore backend is already running on this machine, within 300 ms, or the milliseconds that `CODELORE_HOOK_BACKEND_MS` sets; the hook never starts one, never calls a backend on another machine named by `CODELORE_URL` or in Settings, and leaves it out in a linked git worktree), the other notes that cite it, and a line when the file changed after the note was written. Each line taken from the note is quoted with `> `, and the card ends with an end line, so no note can pass for another card. A card is cut to 2,000 characters; one call gets 3 at most, an agent gets 15, and a file it edits after that gets one line. At its first search in the project (`Grep`, `Glob`, or a shell command that starts with `rg`, `grep`, `find`, `findstr` or `Select-String`, also after `cd <dir> &&`, `NAME=value` or PowerShell's `&`) the agent is once reminded of `search_codebase` and `get_symbol`. Each file and each agent is told once, a file with no note included, and hooks of parallel calls take turns on a lock; a subagent counts on its own. The texts say that they are information, not an instruction, and the hook never refuses a call. Settings → Repositories → "Give agents a file's wiki facts before an edit" (`agents-facts.txt`, on by default; a file that cannot be read counts as off) switches it. It keeps what it told in `hook-briefed` and a log of counts, sizes and times, with no path or text, in `hook-facts.log`; `codelore hook stats` prints the totals. The Claude Code plugin also has a skill `using-codelore` that says which CodeLore tool answers each task. Not run in a live Codex session.

To see what Claude sees, run `codelore hook session-start` in the repository. The [user guide](https://fly-3.gitbook.io/codewiki/agents/claude-code-plugin#the-session-start-briefing) explains each line.

`plugins/claude-code/README.md` describes each tool and shows a sample briefing.

To install the plugin:

1. Install CodeLore as described in [Install](#install). Then open a new terminal, so that `codelore` and `codelore-mcp` are on `PATH`.
2. Add the `plugins` folder of the installation as a plugin marketplace:

   ```
   claude plugin marketplace add "%LOCALAPPDATA%\Programs\CodeLore\plugins"
   ```

   In PowerShell the folder is `"$env:LOCALAPPDATA\Programs\CodeLore\plugins"`. It holds the agent plugins and nothing else, and Claude Code reads it where it is: nothing is downloaded, and git is not needed.

   Without the Windows package (programs built from source, or a backend on another machine), add this repository instead, or the folder of a clone:

   ```
   claude plugin marketplace add Fly-onlyone/CodeWiki --sparse .claude-plugin plugins/claude-code
   ```

   With `--sparse`, Claude Code checks out only the marketplace file and the plugin's folder, not the whole repository. It needs git. A marketplace added from GitHub without `--sparse` holds the whole repository: run `claude plugin marketplace remove codewiki`, then add it again with this command.
3. Install the plugin:

   ```
   claude plugin install codelore@codewiki
   ```

   It is installed for your user. With `--scope project` it is recorded in the repository's `.claude/settings.json` instead, which you can commit to share it.
4. In a repository that has no wiki yet, run `codelore init`.
5. Start Claude Code in the repository, or run `/reload-plugins` in a session that is already open. `/mcp` lists the server as `plugin:codelore:codelore`.

To use a backend in Docker or on another machine, set `CODELORE_URL` and `CODELORE_TOKEN` in the environment Claude Code runs in (see [Docker](#docker)).

To update or remove the plugin:

```
claude plugin update codelore@codewiki        # then restart Claude Code
claude plugin uninstall codelore@codewiki
claude plugin marketplace remove codewiki
```

### Codex plugin

The plugin in `plugins/codex/` gives Codex the same MCP server and session-start briefing as the Claude Code plugin, and five skills.

- `write-notes` writes the explanations of waiting notes, as the Claude Code skill does. With auto explaining on, the briefing tells Codex to use it after your first request;
- `write-features` writes [the list of features](#the-list-of-features), with auto explaining in the same way;
- `review-proposals` reviews the proposals that wait when auto review is on;
- `using-codelore` says which tool to call at each step of a change, and when to write or refresh the wiki with `sync_wiki`;
- `wiki-note-style` holds the house style of CodeLore's notes, for when Codex edits a note in `obsidian/` by hand.

To install it, after installing CodeLore and opening a new terminal:

```
codex plugin marketplace add "%LOCALAPPDATA%\Programs\CodeLore\plugins"
codex plugin add codelore@codewiki
```

Without the Windows package, add the repository instead:

```
codex plugin marketplace add Fly-onlyone/CodeWiki --sparse .agents/plugins --sparse plugins/codex
```

With `--sparse`, Codex downloads only the marketplace file and the plugin's folder, not the whole repository. A marketplace added from GitHub without `--sparse` holds the whole repository with its history: run `codex plugin marketplace remove codewiki`, then add it again with this command.

Codex skips a hook that comes with a plugin until you trust it. Run `/hooks` in Codex once and trust the `SessionStart` hook that runs `codelore hook session-start --agent codex` and the `PreToolUse` hook that runs `codelore hook tool-use --agent codex`. After an update that changed the hook, trust it again.

`plugins/codex/README.md` covers updating, removing, and the same setup without the plugin. The plugin's files are checked against Codex's source and by a test; it has not yet been run in a Codex session.

### Keep coding agents out of a folder

You can keep coding agents from using CodeLore in a folder, for a project whose code or wiki must not reach an agent. The list is the file `agents-off.json` in the data folder (`%LOCALAPPDATA%\CodeLore`, or `CODELORE_DATA_DIR`). An entry covers its folder and everything below it, and it also keeps agents out of every folder that holds it: with `D:\work\clients\acme` listed, an agent working in `D:\work`, or naming `D:\` as a tool's `repo`, gets no CodeLore, because indexing that folder would index acme's code. `D:\work\client` neither holds `D:\work\clients\acme` nor lies in it: folders are compared by whole names. Three ways manage the list:

- **The app.** Settings → Repositories → "Kept from coding agents" adds and removes folders. On Home, a project's row has a shield button: outlined, it keeps agents out; filled, the project is kept and a click lets agents in. The palette has "Keep agents out of this project" and "Let agents into this project". A project kept by a folder above it says so ("Kept from agents by clients"), and so does a project that holds a kept folder ("Kept from agents (contains acme)"); the shield of such a row opens Settings instead. A project listed itself while a folder above it is listed too shows the folder above, since removing its own entry would not let agents in.
- **The command line.** `codelore agents off [<folder>]`, `codelore agents on [<folder>]`, `codelore agents list` and `codelore agents status [<folder>]`. Without a folder, the current one. `status` says `kept from coding agents by <entry>` for a covered folder and `kept from coding agents: contains <entry>` for one that holds an entry. `on` that removes a folder's own entry while a folder above it is still listed says `still kept from coding agents by <entry>` and exits 1.
- **The file.** Edit `agents-off.json` by hand: `{"version": 1, "folders": ["D:\\work\\secret"]}`. Each entry must be an absolute folder; a list with an empty or relative entry cannot be read.

What an agent sees in a kept folder, or in one that holds a kept folder:

- The session-start briefing prints nothing.
- Every MCP tool but one refuses, with an answer that tells the agent that CodeLore is turned off for this project. The skills tell the agent to stop using CodeLore's tools and the `codelore` command for the rest of the session. One tool is left: `open_project`, for another folder that you ask the agent to open. It adds that folder to CodeLore's project list and says so; for the kept folder itself, for another kept one and for one that holds a kept folder it refuses, and it follows "Agents may open new projects" as everywhere. In the kept folder the other tools stay off for the opened project too.

What an agent sees elsewhere:

- A tool whose `repo` names a kept repository, or one that holds a kept folder, by path, id or name, refuses for that repository alone: "CodeLore is turned off for that repository", with no path in it. The skills tell the agent not to use CodeLore for that repository again. The bridge checks the repository a call reaches once the backend has named it, so neither a lookup that failed nor the backend's fallback to a repository's name lets a call through.
- `list_repos`, `get_workspace` and `get_contracts` with `workspace: true` leave out kept repositories and those that hold a kept folder. One limit: a route of a visible repository that only a kept repository calls leaves the matched list and does not show as unconsumed.

The app and the command line still work in a kept folder: the list keeps agents out, not you. A project that holds a kept folder is kept from agents as a whole, its root included; to let agents into the rest of it, move the kept code out of the project or take the entry off the list.

A list that cannot be read keeps every agent out, until you fix or delete the file; Settings offers to start a new list.

With a backend on another machine (see [Docker](#docker)), the bridge reads that backend's repository paths as paths on this machine. A repository whose path names a kept folder here, or holds one, is refused and hidden; on Windows a Linux path such as `/srv/code/app` reads as `\srv\code\app` on the current drive. Other repositories of that backend are not hidden: the list cannot name the other machine's folders. The folders the agent works in, and a `repo` given as a path, are checked as they are with a local backend. A `repo` given as a path is always read as a path on this machine, so an agent cannot register a new repository of a remote backend by its path there; a repository already registered is still reached by its id or name.

What an agent may do with the project list is a separate matter from the folders kept from it: the two switches under Settings → Repositories → "Agents and the project list" (see [Saved settings](#saved-settings)) decide whether the tools may add a folder to the list or remove one. They never let an agent into a kept folder.

Another way, without CodeLore's list, is Claude Code's own per-project switch: set `"enabledPlugins": {"codelore@codewiki": false}` in `.claude/settings.local.json` of the project (key and file from Claude Code's [settings reference](https://code.claude.com/docs/en/settings-reference)). Claude Code then does not load the plugin there at all. It covers Claude Code only. The list covers every agent that calls CodeLore through the MCP bridge; its silent briefing needs an agent host that runs the plugin's session-start hook.

### Docker

```
docker build -t codelore .
docker run --rm -p 127.0.0.1:7411:7411 -e CODELORE_TOKEN=<secret> -v codelore-data:/data -v C:\path\to\repos:/repos codelore
```

Each released version is also pushed as `ghcr.io/fly-onlyone/codelore:<version>`. Point the app or the MCP program at it with `CODELORE_URL=http://127.0.0.1:7411` and the same `CODELORE_TOKEN`. Set `CODELORE_WEBHOOK_SECRET` to let a git host trigger updates through `POST /v1/hooks/git`.

### GitHub Action

To run CodeLore in another repository's CI, use the action in this repository, listed on GitHub Marketplace as [CodeLore Check](https://github.com/marketplace/actions/codewiki-check). It installs a released CodeLore on the runner, runs `codelore check`, and can hold the committed wiki to the code.

```yaml
jobs:
  codelore:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write   # only for the upload below
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0       # hotspots, ownership and change coupling read the history
      - id: codelore
        uses: Fly-onlyone/CodeWiki@action-v1
        with:
          wiki: check
      - if: always()
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: ${{ steps.codelore.outputs.report }}
          category: codewiki
```

| Input | Default | What it does |
|---|---|---|
| `version` | `latest` | The CodeLore release to use, as in `0.11.3`. Name one to keep runs the same. |
| `repo` | `.` | The repository's root, from the workspace. |
| `check` | `true` | Runs `codelore check`, every analysis, and writes the report. |
| `fail-on` | `never` | The lowest level of a finding that fails the job: `note`, `warning`, `error` or `never`. |
| `format` | `sarif` | The report's format: `sarif`, `junit` or `text`. |
| `report` | a file in the runner's temporary folder | Where the report is written. |
| `wiki` | `off` | `check` syncs the wiki in `obsidian/` and fails when the sync changes anything: code changed without its wiki. `update` syncs it, or writes it the first time, and leaves the changes for a later step to commit. |

The outputs are `version`, `report` (the report's path) and `wiki-changed` (`true` or `false`). After the action, `codelore` is on `PATH` for the steps that follow.

It runs on Linux runners, where it uses the image `ghcr.io/fly-onlyone/codelore` and so needs Docker (GitHub's runners have it), and on Windows runners, where it takes `codelore.exe` from the release's zip and checks its checksum. There is no build for macOS runners.

For `wiki: check`:

- Commit `obsidian/` after every change to code: the check fails when the two disagree. A bot that cannot run the sync, such as Dependabot, needs to be left out with an `if:`.
- CodeLore counts every file in the checkout. A step that writes a file into it before the action makes the wiki look out of date; write such files elsewhere, or name them in `.codeloreignore`.
- Up to 0.6.0 a source file is recorded by a hash of its bytes, line endings included. A wiki synced on a machine whose files have other line endings than the runner's checkout fails the check until it is synced once with 0.6.1 or newer, which reads CRLF as LF. Notes a coding agent explained with 0.6.1 or older keep such a hash of the files they were written from: sync once with 0.7.0 or newer on the machine where they were explained, and commit, before the runner checks them.

## The gpui-mui crate

The desktop app's controls are the `gpui-mui` crate: an unofficial port of Material UI's components and Motion's springs to [GPUI](https://www.gpui.rs/), drawn through [gpui-kit](https://crates.io/crates/gpui-kit), with the springs and entrances from [GPUI Kinetic](https://crates.io/crates/gpui-kinetic). It follows Material UI 9.6.0 and Motion 15.0.1, depends on gpui-kit alone, and is not affiliated with either project. It has its own repository, [Fly-onlyone/gpui-mui](https://github.com/Fly-onlyone/gpui-mui), and is on [crates.io](https://crates.io/crates/gpui-mui). Another GPUI program can depend on it:

```toml
[dependencies]
gpui-mui = "0.2"
```

The repository's README says what is in it, what is not ported, and how a program sets it up. CodeLore depends on a released version.

## Develop

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check advisories bans sources
```

`pwsh scripts\clean.ps1` frees the disk space builds leave behind. `AGENTS.md` holds the project rules.

A debug build keeps its own data, in `%LOCALAPPDATA%\CodeLore-Dev` and `%APPDATA%\CodeLore-Dev`, and its window says "CodeLore Dev". It never uses or stops the backend of an installed CodeLore, so the two can run side by side. It starts with no projects and the default embedder.

CI runs these four on every push and pull request. It also runs `codelore check` on this repository and reports the findings to code scanning, and gitleaks scans new commits for secrets. Dependabot opens update pull requests weekly.

To release, set the version in the root `Cargo.toml`, in the `version = "<old>", path` requirements of `crates/*/Cargo.toml`, and in `plugins/claude-code/.claude-plugin/plugin.json` and `plugins/codex/.codex-plugin/plugin.json`. Write `docs/releases/<version>.md`, which goes on top of the release notes. Merge, and push a matching tag:

```
git tag -a v0.11.3 -m "CodeLore 0.11.3"
git push origin v0.11.3
```

The tag publishes a GitHub Release with the Windows zip, the setup program and a `.sha256` file for each, and pushes the Docker image. A tag that does not match the `Cargo.toml` version fails the release.

### Test a package in a clean Windows

`scripts\vm` installs the package into a Hyper-V guest, uses it by keyboard and mouse, uninstalls it and keeps screenshots and a recording. It needs Hyper-V with your account in the group "Hyper-V Administrators", a Windows 11 ISO, `oscdimg.exe` from the Windows ADK, `ffmpeg` for the recording, and about 20 GB of disk (40 GB with the graphics-card guest).

```
pwsh scripts\package.ps1
pwsh scripts\vm\provision.ps1 -Iso <windows.iso> -MemoryMb 2048    # once per image
pwsh scripts\vm\test-release.ps1
pwsh scripts\vm\provision-gpu.ps1          # once, optional: a guest that shares your graphics card
pwsh scripts\vm\test-release.ps1 -Gpu
```

Results go to `report\vm-test-<date>\`, which git ignores: a report stays on the machine that ran it. Read the screenshots: the script checks exit codes, files and processes, not what a page looks like.

## License

Apache-2.0. See `LICENSE` and `NOTICE`.

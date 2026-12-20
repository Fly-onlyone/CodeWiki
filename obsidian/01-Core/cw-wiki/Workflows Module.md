---
tags: [core, cw-wiki, module]
---

# Workflows Module

> The GitHub Actions workflows of a repository as the planner and the renderer share them: which local actions and reusable workflows each one uses, the command lines of its steps, and the units and files those commands point at.

## What it does

This module sits between the workflow facts that [[Actions Module]] reads and the CI notes that [[Ci Module (render)]] writes. It answers questions that one workflow file cannot answer alone: which local actions and reusable workflows does a workflow use, which local actions does nothing use, what commands does a step run, and which crate, package or file does each command point at.

The planner builds one `WorkflowView` for the repository, and the renderer asks it for facts. Both see the same answers, so a note and the plan never disagree.

## Source

- `crates/cw-wiki/src/workflows.rs` — module `cw_wiki::workflows`

## How it works

`WorkflowView::new` runs once, when [[Repo]] is built. It sorts the workflow files by path. For each job it finds a `uses:` that starts with `./` and names another workflow file of the repository, and each step's `uses:` that names a folder with an `action.yml` or `action.yaml`. A path with `${{` in it is never followed. The local actions that no workflow uses, and the Dependabot file, are kept for the guide `From Push to Release`. `guide_sources` lists them as that guide's sources: the Dependabot file, at most 20 unused actions, then at most 10 workflow files, those with the most jobs first. `title_name` makes the note's title from the file name: marks that Markdown would read, and invisible characters, become spaces, and a long name is cut.

`job_facts` turns each step's `run:` script into `CommandLine`s with `command_lines_from`. It joins lines that end in `\` or a backtick, drops comments and shell words that run nothing, splits on `&&`, `||` and `;`, and keeps only the first command of a pipe. It skips the body of a here-document, follows a `cd` so later lines know their folder, and puts back the old folder at the end of a group in parentheses. Each line gets a label such as build, test or lint from [[Commands Module]].

A step starts in its own working directory, else its job's, else the workflow's, else the root. `targets` then points each line at a unit or a file: flags such as `cargo -p` or `npm -w` name a unit, else the folder of a `cd` does, and a word that is a file of the repository is a file target.

## Items

- `pub(crate) const MAX_JOBS_LISTED: usize` — jobs a workflow note lists before it counts the rest.
- `pub(crate) const MAX_STEPS_LISTED: usize` — steps a workflow note lists for one job before it counts the rest.
- `pub(crate) const MAX_NAMES_LISTED: usize` — names a note lists in one line, or lines of one kind, before it counts the rest: events, filter values, inputs, secrets, environment variables, `needs`, targets, matrix entries and local actions.
- `const MAX_DIR_BYTES: usize` — the most bytes of a working folder a note follows; a longer one is no folder (the step is read as at the root).
- `const MAX_STEP_COMMANDS: usize` — the most command lines read from one step; what follows is not looked at.
- `pub(crate) struct WorkflowItem<'a>` — A workflow file with what the rest of the repository says about it.
- `pub(crate) enum Target` — what a command line points at.
- `pub(crate) struct CommandLine` — one command of a step.
- `pub(crate) struct JobFacts` — the steps of a job, read.
- `pub(crate) struct WorkflowView<'a>` — internal struct; used by `Repo`.
- `const MAX_TITLE_NAME_BYTES: usize` — the most bytes of a file name a title keeps, so that the file name of the note stays under the limit of a file system.
- `pub(crate) fn is_invisible(c: char) -> bool` — whether `c` draws nothing or changes the direction of the text around it.
- `fn title_name(name: &str) -> String` — the file name of a workflow as its note's title holds it: a backtick is an apostrophe, marks and invisible characters are spaces, runs of spaces are one, and a name over `MAX_TITLE_NAME_BYTES` is cut. Two names may give one title; the vault tells their notes apart.
- `fn local_path(uses: &str) -> Option<String>` — the repository-relative path a `uses:` names when it starts with `./`.
- `fn action_file(files: &HashSet<&str>, dir: &str) -> Option<String>` — the action file of the local action in `dir`, when the repository has one.
- `pub(crate) fn step_lines(step: &Step) -> Vec<CommandLine>` — the command lines of a step: its script split into commands, each with the label of its line.
- `fn command_lines(script: &str) -> Vec<CommandLine>` — the commands of a script. It is split on line breaks, `&&`, `||` and `;`, and of a pipe only the first command is kept. A line that ends in `\` or a backtick goes on in the next one. Comments, blank lines and the shell's control words are left out; a `cd` runs no command of its own, but the folder it moves to is that of the lines after it.
- `fn command_lines_from(script: &str, start: Option<String>) -> Vec<CommandLine>` — the commands of a script that starts in the folder `start`.
- `group_inner` — A command inside a group: the text without the `(` or `{ ` that opens the group and the `)` or `}` that closes it, when it has no pair of its own (`$(date)` and `${HOME}` keep theirs). The flags tell whether the segment opened and whether it closed a group in parentheses. The `)` that closes a group is the first one outside quotes that no `(` of the segment and no `$(` of an earlier segment of the line (`substitutions`) pairs; what follows it (a redirection) is dropped. In a `case` (`in_case`) a word before a `)` that follows `in`, a `|` or the start of the segment is a pattern, which closes nothing.
- `fn join_dir(cwd: Option<&str>, dir: &str) -> Option<String>` — the folder `dir` names when a script stands in `cwd`; `None` when it leaves the repository or names a folder only the runner knows.

And 9 more items.

## Depends on

- [[Commands Module]] — uses `label_of_line`, `without_prefixes`, `words_of`
- [[Actions Module]] — uses `Step`
- [[Scan Module]] — uses `scan_repo`
- [[Key]] — uses `path`
- [[Job]] — uses `Job`
- [[Workflow]] — uses `Workflow`
- [[RepoFacts]] — uses `RepoFacts`
- [[Label]] — uses `Label`

## Used by

- [[cw-wiki]] — from `a_new_way_of_writing_the_facts_keeps_the_explanation`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `a_python_src_layout_without_init_files_is_one_unit_whose_imports_resolve`, `a_react_project_links_its_modules_through_the_aliases_of_its_tsconfig`
- [[codelore]] — from `assert_no_backend_started`, `claude_skills_are_named_after_their_folders`, `codex_skills_are_named_after_their_folders`, `collect`
- [[Ci Module (render)]] — from `list_and`, `list_with`, `node_label`, `step_text`
- [[Decisions Module]] — from `create`, `list`
- [[Query Module]] — from `find_entry`, `write_note`
- [[Words Module]] — from `is_hidden_mark`, `one_line`
- [[Machine]] — from `crate_manifest`, `nuget_description`
- [[Repo]] — from `Repo`, `build`

## Tested by

14 tests inline in `crates/cw-wiki/src/workflows.rs`.

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --lib workflows::tests::
cargo test -p codelore --test hook
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests inline in the module hold the shell reading: a script is split into the commands a person would run, comments and control words are left out, and a pipe keeps only its first command. They hold the group, `case` and here-document rules, including that a long run of closing parentheses is read in one pass. They hold that a folder over the cap names no unit, that a `cd` moves the lines after it, and that the view finds called workflows, local actions, unused actions and the Dependabot file. Titles are checked against marks, invisible characters and long or wide names.

The pipeline tests that send whole workflow files through the wiki check the notes that come out: a file that does not parse still gets a note, a name with a backtick passes the linter, a job that calls an unreadable workflow links to its note, a local action is a source of the note that uses it, and the size limits hold for many names and commands.

The suites in the brief reach this code only because they generate a wiki first. The fixtures in `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs` and `crates/cw-wiki/tests/pipeline/js_python_units.rs` have no workflow file. The briefing and explanation suites check what waits for an agent and which sections it may write. The hook suite runs the real `codelore` program on a demo crate with no workflow. The plugin suite reads the plugin files in `plugins/`. None of them says anything about how a workflow is read.

Left unprotected: shell the reader does not model, such as a command built by a variable, and the caps on listed jobs, steps and names, which this module sets and the renderer applies.

## Gotchas

- The reading is not a shell. A command built from a variable, a function or an alias is not seen, and a `cd` the reader cannot resolve leaves later lines at the previous folder.
- Only the first command of a pipe is kept. `a | b` shows `a` alone.
- A `uses:` with an expression, such as `./${{ matrix.dir }}`, is never followed, so the action does not count as used.
- A working folder longer than 1,024 bytes, one that starts with `/`, `~`, `$` or `-`, one with an expression or a colon, and one that leaves the repository are no folder: the step is read as at the root.
- At most 2,000 commands are read from one step. Longer scripts are cut.
- Two workflow files can give one title. The vault tells their notes apart.

## See also

- [[_index]]
- [[cw-wiki]]

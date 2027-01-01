---
name: wiki-note-style
description: Use before you create or edit a Markdown note in a CodeLore wiki (the `obsidian/` folder of a repository that has `obsidian/_HOME.md`). Gives the house style CodeLore's own notes follow: frontmatter, title, summary, section order per kind of note, links and length.
---

# Wiki note style

CodeLore checks every note it writes against a house style and throws away text that breaks it. Notes edited by hand are checked more loosely, but they should read like the rest of the wiki. Follow these rules whenever you write in `obsidian/`.

## Before you edit

- If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it.
- If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.
- Prefer `sync_wiki` when a note is only out of date: CodeLore rewrites it from the code. Edit by hand to add what the code cannot show, such as a reason, a constraint or a gotcha.
- A note you edit counts as edited by a person from then on. CodeLore never overwrites it again; when the code behind it changes, the new text waits as a proposal for review.
- Never edit anything under `obsidian/.codelore/`.
- To record a decision, run `codelore decisions --new "<title>"` instead of creating the file yourself.

## Shape of a note

1. **Frontmatter** holds only `tags`, and the list is not empty. Example: `tags: [core, cl-wiki, module]`.
2. **Title**: one `# Title` heading. The file name is the title plus `.md`.
3. **Summary**: one sentence in a `>` blockquote directly under the title. It says what the thing is for, not how it works.
4. **Sections**: `## ` headings from the note's template, in the template's order. Leave a section out rather than leave it empty. Keep the headings the note already has.
5. **`## See also`** is the last section. Its first link goes up the map: `[[_index]]` in an ordinary note; `[[_HOME]]` in a zone map such as `01-Core/_index.md`.

## Section templates

Every heading is optional, but the order is fixed. Recognise a note's kind by the headings it already has.

| Kind of note | Sections, in order |
|---|---|
| Module, crate or type | What it does, Source, How it works, Items, Depends on, Used by, Tested by, What the tests protect, Gotchas, See also |
| Architecture flow, operations | Source, How it works, Depends on, Used by, Gotchas, See also |
| Test suite (`Tests of <unit>`) | What it protects, Source, How it works, Tests, Protects, Gotchas, See also |
| CI workflow (`CI Workflow (<file>)`) | What it checks, Source, Triggers, Jobs, When it fails, Run it locally, See also |
| Pattern | When to apply, The pattern, Why, Don't, See also |
| Integration | What it does, Used for, Configuration, Wire-up, Auth mode, Gotchas, See also |
| Glossary entry | Definition, See also |
| Decision record | Status, Context, Decision, Consequences, See also |

The home note `_HOME.md` and the folder maps `_index.md` have no template.

What the sections of a module, crate or type note hold:

- **What it does**: what the thing is for and what a user of the program sees of it, in plain words. CodeLore copies it from the module's own comment.
- **How it works**: what happens when the thing is used, as numbered steps: who calls in, and what that call does next. CodeLore lists the calls in the order they stand in the source. It cannot see a condition or a loop, so add those from the code: "when `on` is true, `set` calls `write`; otherwise `remove`".
- **Items**: one bullet for each function, type and constant, with its signature and what it does. Keep the bullets and the code span each one starts with.
- **Gotchas**: what a maintainer could get wrong.
- **Tested by**: the tests that reach the code, their commands, and links to the suite notes. CodeLore writes it; keep it as it is. It says `No test reaches this code.` or `No test file reaches this code within three steps.` when none does.
- **What the tests protect**: only in a note a test reaches. The behaviour the tests pin down, as what the code promises, and what they leave unprotected. Do not list test names, and give no number of tests (write "the tests check", not "three tests check"): `Tested by` has them. Do not restate **How it works**. When a brief of the `write-notes` skill lists this section, never leave it out: a note sent without it waits again.

In a test suite note, CodeLore writes **Source**, **Tests** (the files, the test names and the command to run each) and **Protects** (the notes whose code the tests reach). **What it protects** says which behaviour of the product the suite guards and what kind of tests these are: end to end, against a fixture repository, a table of inputs. **How it works** says how a test is set up (fixtures, helpers, temporary folders, servers it starts) and how to run one alone. **Gotchas** says what makes the tests fail without a bug: a tool or the network they need, an order they depend on, slowness, a platform limit.

In a CI workflow note, CodeLore writes **Source**, **Triggers** and **Jobs** from the workflow file. **What it checks** says what the workflow guards, in the product's terms: which properties of the code or the release hold when it is green, and for which events. **When it fails** says, for each job or group of steps that can fail for a different reason, what a failure usually means and what to do first, from what the file and its scripts show. **Run it locally** holds the commands a developer can run on their own machine, in the order the workflow runs them, in a `sh` code fence, and says in a sentence or two what cannot be run locally and why. Name a secret or an environment variable, never give its value: a command keeps an expression of `env`, `secrets` or `vars` as written, and a literal credential in a command is replaced by its name. The `From Push to Release` note in `05-Operations` is an operations note: CodeLore draws the diagram in its **How it works**, which you keep, and the text explains the path from a push to a release.

The `Testing` note in `05-Operations` is an operations note. Its **How it works** explains the kinds of tests the repository has and when each runs, scripts and manual tests included. Its **Gotchas** says that the list of files no test reaches means "no test can reach this file through the dependency graph", not a measured coverage figure. The commands and that list are written by CodeLore; keep them.

In an integration note, **What it does** says what the package is, **Used for** which module takes which names from it, **Configuration** where it is declared and at which version, and **Wire-up** how this project uses it: the wrapper to call and what not to call directly.

## Writing

- Clear technical prose in English, 50 to 200 words in the whole note (maps excepted). A module, crate, type or test suite note explains more and may run to 1200 words, as may a CI workflow note, an integration note to 400 words. Explain why, not only what. Write for a developer who is new to the code: say what a thing is for before you name its parts.
- Put every identifier, file name and command in backticks.
- Refer to code by its repo-relative path in backticks, such as `crates/cl-wiki/src/briefing.rs`. Never add a line number.
- Use `**bold**` only for a constraint the reader must not break.
- Keep the bullets under `## Source` and `## Items` as they are; CodeLore writes them from the index.
- Add `## Gotchas` only when the code shows something a maintainer could get wrong: an ordering constraint, a hidden side effect, an invariant that is not obvious, a failure mode.
- Put Mermaid diagrams only in architecture flow, CI workflow and operations notes.

## Links

- Link other notes only as `[[Exact Note Name]]`, and only to notes that exist. Check the name with `search_codebase` or `read_note` first; a link that does not resolve is an error.
- No Markdown links, no embeds (`![[...]]`), no callouts (`> [!note]`), no checklists (`- [ ]`), and no tags in the text: tags belong in the frontmatter.

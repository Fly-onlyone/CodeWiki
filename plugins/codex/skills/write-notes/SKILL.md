---
name: write-notes
description: Use this skill when the user asks to write the wiki notes, explain the notes, write notes for a folder, explain one note, update the wiki explanations, or write the notes that wait. Also use it after finishing a code change in a repository that has a CodeLore wiki, to refresh the notes about the changed files. Writes the explanation and the pictures of CodeLore notes through the `codelore` MCP tools.
---

# Write wiki notes

CodeLore writes each wiki note from the code: where the thing is, its items, what it depends on. Those are facts, and CodeLore keeps them current. It cannot say what the thing is for, how it works, or what can go wrong. Writing that is this skill's task.

If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it.

If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.

A note is written through three MCP tools. Never edit a file in `obsidian/` to do it: a note edited as a file counts as edited by a person, and CodeLore stops updating it.

| Tool | Use |
|---|---|
| `sync_wiki` | Bring the notes' facts up to date with the code. |
| `list_waiting_notes` | The notes that wait: those behind the code first, then those never explained, then those that lack only `What the tests protect`. |
| `get_note_brief` | One note: its text, the sections to write, the files to read, the limits. |
| `submit_note` | Send the sections and pictures written for one note. |

## What to write

The request is what the user asked, in words: a note, a folder, the notes that wait, the notes about changed files, and optionally a number.

| Request | Notes to write |
|---|---|
| nothing named, or the notes that wait (`waiting`) | The first notes of `list_waiting_notes`. 5 unless a number is given. |
| the changed files (`changed`) | Notes about the files changed in this session, or the uncommitted files that `git status` lists. Pass them as `files`. At most 3 unless a number is given. |
| a folder, written with a `/` at the end | The waiting notes in that folder of the wiki. Pass it as `folder`. |
| any other name | That one note, by name or by path. Skip the list and get its brief. |
| a number, or `all` | The most notes to write, or every waiting note. |

**Starting without being asked.** After finishing a code change, write the notes about the changed files, at most 3, and tell the user in one line that the notes were written. When the session briefing says auto explaining is on, then after you finish the user's first request, explain as many waiting notes as the briefing says with this skill: call `list_waiting_notes` with `limit: 20` and `claim: true`, not the default of 5, and list again until that many are written or no note waits. Then tell the user in one line how many you wrote. The briefing may order a sync alone, when the wiki is behind the code and no note waits: step 1 of the procedure is that sync; it also removes the notes of code that is gone, and the run ends when the list of step 2 is empty. Otherwise a count of waiting notes is not a request: writing many notes spends the user's usage allowance, so it needs their request.

## Procedure

1. Call `sync_wiki` once. A note explained against old facts is refused.
2. Call `list_waiting_notes` with the `folder` and `files` of the request, `limit` set to the number of notes still to write, and `claim` set to `true`. The notes listed are kept for you for 30 minutes and other agents get other notes; submitting a note frees it. Skip this for a single named note.
3. For each note, in the order listed:
   1. Call `get_note_brief`. If it starts with `STOP`, call `sync_wiki` and get the brief again. If it answers `No such note`, the note went with the code it described: count it as skipped and go on.
   2. Read every file the brief lists, whole. Read further files when the answer is not in them: a caller, a type, a test. Keep the paths of those further files.
   3. Write the sections under "Your sections", following the next two parts of this skill.
   4. Call `submit_note` with the brief's `base`, the sections, the pictures, the further files as `read`, and `model` set to `codex`.
   5. Act on the answer:
      - `Saved`: go on to the next note.
      - `Not saved. Fix each of these`: fix what each line names and submit again with the same `base`. After three attempts, skip the note.
      - `Call get_note_brief again`: the note changed. Get the brief again and write from it.
      - `Call sync_wiki`: sync, get the brief again, write from it.
      - `CodeLore is busy`: other agents are ahead of you and nothing was changed. Make the same call again; it waits for its turn. The same goes for every other CodeLore tool.
      - `No such note`: a sync removed the note meanwhile, because what it described is gone. Count it as skipped and go on.
      - `Not written ... Proposal`: the owner edited this note, so the text waits for their review. Count it as proposed and go on. Never approve a proposal.
4. `list_waiting_notes` lists at most 20 notes at a time. When the number asked for is larger, or `all`, go back to step 2 for the next notes. Never write a note again that you skipped in this run. Stop at the number asked for, or when the list comes back empty.
5. End with one line: how many notes were written, how many proposed, how many skipped and why, and how many still wait.

## The sections

Write only the sections the brief lists as yours. The brief also lists the sections CodeLore writes; a heading from that list is refused.

| Section | What it holds |
|---|---|
| What it does | What the thing is for, in two to five sentences a developer new to the code can follow. The problem it solves and who uses it. No list of its functions: `Items` has that. |
| How it works | The path from a cause to its result: what starts it, what happens in which order, under which condition, and what happens on an error. Name the functions in backticks. In a flow or operations note the diagram or the commands stand above this text already; say what they do not show. |
| What the tests protect | For a crate, module or type that a test reaches: the behaviour the tests hold in place, in terms of what the code promises, and what they leave unprotected. Only when the brief lists it. See "Notes about tests" below. |
| What it protects | For a test suite note: the behaviour of the product that the suite guards, and what kind of tests these are. See "Notes about tests" below. |
| What it checks | For a workflow note: what the workflow guards, in the product's terms, and for which events. See "Notes about CI" below. |
| When it fails | For a workflow note: what a failure of each job usually means and what to do first. See "Notes about CI" below. |
| Run it locally | For a workflow note: the commands a developer can run on their own machine, and what cannot be run locally. See "Notes about CI" below. |
| Gotchas | What surprises: an order that matters, a limit, a value that must not change, a platform difference, a failure that is silent. One bullet for each. |
| Wire-up | For an integration: where the package is set up, and how a call reaches it. |
| Auth mode | For an integration: how it signs in, and where the secret comes from. Never a secret's value. |
| Why | For a pattern: the reason the code follows it, and what went wrong or would go wrong without it. |
| Don't | For a pattern: the mistakes the pattern prevents, one bullet for each. |

Rules for every section:

- Write what the code shows. State a reason only when the code, a comment or a test gives it. When a section has nothing true to say, leave it out; a note without `Gotchas` is better than one with invented gotchas. The one exception is `What the tests protect`, when the brief lists it.
- A section an agent already wrote stays unless it is wrong or behind. The brief says who wrote each.
- Write for a developer in their first week: short sentences, plain words, one idea in a sentence. Explain a term of the project the first time it appears.
- At most 300 words in a section.
- Link to another note as `[[Note Name]]`, and only to a note whose name appears in this note or in the list of waiting notes. A link to a note that does not exist is refused.
- No `#` or `##` heading inside a section; `###` is allowed. No Markdown link, no callout (`> [!note]`), no checklist, no file name with a line number such as `main.rs:42`.
- A path in backticks names a file or folder of this repository: write it whole, from the repository root (`src/net/socket.rs`). Write an import specifier with its quotes, as the code has it (`"./util/text"`), and a made-up path or another project's file in plain words. CodeLore reports a path in backticks that the repository does not hold.
- Never copy a secret, a token or a key from the code into a note.

### Notes about tests

Rules write the facts about tests and you write what they cannot see. Never copy their facts into your sections: they keep them current and a copy goes stale.

- **`Tested by`** is the rules' section of a crate, module or type note: the tests that reach its code, their commands, and links to the suite notes. When no test reaches the code it says `No test reaches this code.` or `No test file reaches this code within three steps.`
- **`What the tests protect`** is yours, in a crate, module or type note. Write it only when the brief lists it under your sections; when it does not, no test reaches the code, and a submit that holds it is refused. When the brief lists it, write it in the same submit as the other sections, also for a note never explained: a note sent without it waits again as `incomplete`. Find the tests first. For a module or type, the test files that `Tested by` lists are among the brief's sources, so you read them in step 2 (the list stops at eight files and says "and N more"; find the rest with Glob or Grep). For a crate with tests of its own, `Tested by` links suite notes instead of files: read those notes with `read_note`, open the test files they list, and read the tests inside the crate's own files too. For a crate no test reaches directly, `Tested by` lists the nearest test files like a module's, and they are among the sources. Say which behaviour the tests pin down, as what the code promises ("a refund never exceeds the payment"), and what they leave unprotected: a branch, an error path, an input no test uses. A reader should learn what a failing test would tell them, and what could break without any test noticing. Do not list test names, and give no number of tests (write "the tests check", not "three tests check"): `Tested by` has them. Do not restate `How it works`. If the tests only run the code and assert little, say so. If you cannot tell what a test checks, still write the section: say which tests run this code, that you found no check you could name, and what they leave unprotected. Never leave it out when the brief lists it: the note then waits as `incomplete` again. This is the one exception to leaving out a section that has nothing to say.
- **A note that waits as `incomplete`.** When `list_waiting_notes` shows `why` is `incomplete`, the note is explained and up to date and lacks only `What the tests protect`. Get the brief, read the tests, and send that section alone. Do not resend or rewrite the other sections: they are right, and a section sent again loses its picture unless you send a picture with it. A submit that holds only some sections keeps the others.
- **A note that waits as behind**, with a reason `<path> now tests this code`: that test file began to reach the note's code after its tests section was written. Read the file and rewrite `What the tests protect`. Leave the other sections as they are unless another reason says they are behind.
- **A note that waits as behind**, with a reason `<path> changed`: a file its explanation was written from reads otherwise now. Read each changed file the brief names, check every section that is yours, and send the corrected ones. Name every changed file you read in `read` in the submit, so that the sections you leave as they are stay valid. A submit that does not name a changed file leaves the note behind, and its answer says which file and which sections.
- **A suite note** (`Tests of <unit>`) holds the tests of one crate, package or folder, or of one large test file that has its own note. The rules write `Source`, `Tests` (the files, the test names, the command to run each) and `Protects` (the notes whose code the tests reach). Do not repeat any of that. You write three sections, after reading the test files in the brief's sources whole and the helpers and fixtures they use:
  - `What it protects`: the behaviour of the product that this suite guards, and what kind of tests these are: end to end through a real process, against a fixture repository, a table of inputs for a pure function, and so on.
  - `How it works`: how a test in the suite is set up: the fixtures, the helper modules, the temporary folders, the servers it starts. Say how to run one test alone when the command in `Tests` runs them all.
  - `Gotchas`: what makes these tests fail for a reason other than a bug: a tool or the network they need, an order they depend on, slowness, a platform they do not run on.
- **The `Testing` note** is an operations note, and its sources are the repository's scripted and manual test files and the configuration files of its test runners. No other note explains them, so explain them here. The commands, the counts and the list of files no test reaches stand in the note as facts the rules write: leave them as they are.
  - `How it works`: the kinds of tests the repository has (tests inside the code, tests in their own folder, end to end runs, scripts, manual checks) and when each runs: on every commit, before a release, by hand. Say what each script does, from the script.
  - `Gotchas`: what the list of unreached files does and does not mean. A file in it is one that no test can reach through the dependency graph. It is not a measured coverage figure, and a test the index cannot follow, such as a script or a process another test starts, may run the file anyway. A file not in it has a test that reaches it, which says nothing about how well the test checks it. Write no percentages.

### Notes about CI

Rules write the facts about a repository's GitHub Actions workflows and you write what they cannot see. Never copy their facts into your sections: they keep them current and a copy goes stale.

- **A workflow note** (`CI Workflow (<file>)`) is about one file of `.github/workflows`. CodeLore writes `Source`, `Triggers` and `Jobs` from the file. You write three sections. Read the workflow file itself (it is the brief's first source), the local actions it uses (they are sources too), and open the scripts and commands it runs.
  - `What it checks`: what the workflow guards, in the product's terms: which properties of the code or the release hold when it is green, and for which events. Do not list the jobs: `Jobs` has them.
  - `When it fails`: for each job or group of steps that can fail for a different reason, what a failure usually means and what to do first: which step's output to read, which command to run again locally, which file to fix or regenerate. Write only causes that the file and its scripts show, never a guess.
  - `Run it locally`: the commands of the workflow that a developer can run on their own machine, in the order the workflow runs them, in a `sh` code fence, copied from the file as written: never resolve an expression of `env`, `secrets` or `vars`, leave it as written, and replace a literal credential that stands in a command by its name. Then say in one or two sentences what cannot be run locally and why: a secret, a runner's operating system, a service, a signing key.
- **Secrets and environment variables** are named, never valued. Never write a value, a token, or a guess of one. A command keeps an expression of `env`, `secrets` or `vars` as written, and a literal credential in a command is replaced by its name.
- **A workflow note CodeLore could not read** says so in its `Jobs` section. Write `What it checks` from the file as far as it can be read. Say in `When it fails` that the file cannot be read, and repeat what the sentence in `Jobs` says. Leave `Run it locally` to the commands that are readable.
- **`From Push to Release`** is an operations note. Its `How it works` holds a diagram that CodeLore draws, from events to workflows: keep it. Explain the path in words (`How it works` takes prose only, and a code block there is refused), after the diagram: what happens on a push, on a pull request, on a tag, on a schedule and on a manual start; which workflow gates which; where a release is built and published; and what Dependabot does when its configuration is among the sources. `Gotchas` holds what is easy to get wrong in the order of things: a tag pushed before the checks are green, a required secret, a workflow that runs only on the default branch.
- The general rules above hold for these notes too: the cap on words, no line numbers, and a section left out when nothing true can be said, with no exception here.

## Pictures

A picture is a row of boxes joined by arrows, with marked key points. It stands inside the section it explains. Add one only where it explains more than the text does: a sequence that is hard to hold in the head, or a warning that must not be missed. Most notes need one picture or none. At most two in a note written by this skill; at most one in a section.

Read `pictures.md` in this skill's folder before writing the first picture. It has the four components, the limits and two examples.

A section sent again without a picture loses the picture it had, since that picture explained the old text. The pictures of sections that are not sent stay.

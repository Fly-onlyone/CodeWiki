---
name: write-features
description: Use this skill when the user asks to write the feature list, list the features, say what this software does as features, update the features, or place the notes that are in no feature, and when the CodeLore session briefing orders the list of features. Writes or updates the list of what the software does, in plain words, with the CodeLore notes that belong to each feature, through the `codelore` MCP tools.
---

# Write the list of features

The list says what the software does, for somebody who has never seen the code. The CodeLore app opens with it, and a sync writes one note for each feature. Each feature names the wiki notes that belong to it, so that a reader goes from a thing the software does to the code that does it.

If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it.

If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.

| Tool | Use |
|---|---|
| `get_feature_brief` | The packages with what each is for, hints from the code, the present list with what it leaves out, the icons. With `folder`, the notes of that folder of the wiki. |
| `submit_features` | Send the whole list. It replaces the present one. |
| `read_note` | One note, before you name it in a step. |
| `sync_wiki` | Write the notes about the features. |

Send the list only through `submit_features`. The file behind it, `obsidian/.codelore/features.json`, counts as edited by a person once anybody else changes it.

## What to write

The request is what the user asked, in words. Nothing named means the whole procedure: write the list, or update the one that is there. A request that names what to change leaves the rest of the list as it is.

When the session briefing orders the list, run the procedure after you finish the user's first request. Otherwise a count of notes in no feature is not a request: a run costs the user's usage allowance. For a large repository of 2,500 notes, about 20,000 tokens are read and 5,000 written.

## Procedure

1. When the session briefing or `get_overview` says that the wiki is stale, call `sync_wiki` first. Then call `get_feature_brief` and keep its `base` value.
2. Call it again with `folder` for each package whose notes belong to more than one feature; the brief shows the folders in every large one. Done when you can say for each package which features its notes go to.
3. Write the list by the next parts of this skill. When the brief holds a present list, "Updating a list" comes first.
4. Call `submit_features` with the brief's `base`, the `project` (what the software is called, and one sentence on what it is), all `features`, what is `behind`, and `model` set to `codex`.
5. Act on the answer:
   - `Saved`: go on to step 6. When it names notes that you can place after all, send the whole list once more with the `base` it gives.
   - `Not saved. Fix each of these`: fix what each line names and send the whole list again with the same `base`. Notes that are in no feature are counted only when nothing else is wrong, so a second round of faults is normal. After five attempts, stop and tell the user what is still refused.
   - `Call get_feature_brief again`: the list changed meanwhile. Get the brief again. When its list now holds the notes you were to place, stop; otherwise write from it.
   - `Not written ... Proposal`: a person edited the list. Yours waits for their yes on the Review page. Skip step 6.
   - `CodeLore is busy`: nothing was changed. A sync is running, which can take minutes: wait one, then make the same call again.
6. Call `sync_wiki` once.
7. Say in the chat which features the list has, or which you changed, and which notes are not placed and why.

## Choosing the features

- A feature is something a user sees or does. Ask what a person opens the software for, never how the code is cut. For a library, the user is the developer who calls it; for a service, whoever sends it requests.
- Name only what the code has. The notes and the source are your evidence; a plan in a README, a comment or a switch that nothing reads is no feature.
- Menu entries, commands and routes in the brief are hints. Ten commands that serve one purpose are one feature.
- 5 to 20 features, fewer only in a wiki with fewer than 15 notes about code. Merge two small ones that a user thinks of together.
- The feature a user meets first stands on top, and the order goes on as they would meet the others.
- What serves every feature and is none goes to `behind`: shared libraries, storage, the build, tools of the maintainers. Each entry has the form of a part: `{"name": "Building And Packing", "says": "Makes the program and its installer.", "members": ["01-Core/xtask"]}`. Tests, benchmarks and examples go there by themselves, also out of a folder that a feature names.

## Names and sentences

- A name is what the user would call it, in plain words and Title Case, at most 40 characters, of letters, digits and spaces. The name of a package is refused.
- A sentence says what it does for the user, in one line of at most 180 characters, without Markdown. Every word must make sense to somebody who has never programmed in this project: no name of a type, a function, a package or a file.

| | Name | Sentence |
|---|---|---|
| Good | `Git` | Commits, branches, history and conflicts, without leaving the window. |
| Bad | `Git UI Panel Layer` | Renders `GitPanel` and forwards staging actions to the store. |

- `icon` is one of the names the brief lists; take a different one for each feature.
- `close` names up to 4 other features a reader would look at next.

## Members

A member says which notes belong to a feature or a part, by their path in the wiki:

| Member | Holds |
|---|---|
| `01-Core/git_ui` | Every note in that folder, also those that come later. Take this one first. |
| `01-Core/project/Git*` | The notes whose path starts like this. For a large package that several features share. |
| `01-Core/project/Search.md` | That one note. |

- The longest member that fits a note wins. So one feature may hold `01-Core/project` and another `01-Core/project/Git*`.
- A member stands once in the whole list, and a note is in one place.
- At most a tenth of the notes about code may be left over. Place the rest with folders, and leave over only what you could not place truthfully.

## Parts

Give a feature parts from about 15 notes on, at most 12. A part is named by what it does (`The Commit Window`, `Conflicts`), under the same rules as a feature. The feature's own `members` then hold only what belongs to no part.

## Steps

The steps show the way through the code for the most common thing a user does with the feature, from what they do to what happens. Title them as `How A Commit Happens`, under the rules of a sentence.

- 2 to 8 steps. `does` says what happens, `note` is the path of the one note about the code that does it, `says` what that code adds.
- Read each note with `read_note` before you name it, and its source where the note does not say what happens next. Write a step only when you saw in the code that the one before leads to it.
- Give steps to every feature whose way you could follow, and leave them out of the others.

One feature as it is sent:

```json
{
  "name": "Git",
  "icon": "branch",
  "says": "Commits, branches, history and conflicts, without leaving the window.",
  "members": ["01-Core/git", "01-Core/project/Git*"],
  "parts": [
    {
      "name": "The Commit Window",
      "says": "Choose files or single lines, write a message, commit.",
      "members": ["01-Core/git_ui/Commit*", "01-Core/git_ui/Changes Module.md"]
    }
  ],
  "steps": {
    "title": "How A Commit Happens",
    "list": [
      {
        "does": "You tick files, or single lines, in the window.",
        "note": "01-Core/git_ui/Commit Panel Module.md",
        "says": "It shows the changes, and a field for the message."
      },
      {
        "does": "Only the chosen lines go to Git.",
        "note": "01-Core/git/Commit Module.md"
      }
    ]
  },
  "close": ["Editing"]
}
```

## Updating a list

- Start from the present list and send all of it again: a feature you leave out is gone.
- Keep the names and the order. People know them, and a renamed feature is a new note.
- Place what the brief calls not placed: in the feature it serves, in `behind`, or in a new feature when the software does something new.
- Change what is there only where the code proves it wrong, and take out a feature only when its code is gone.
- When the brief says that a person edited the list, keep their words. What you send becomes a proposal that they approve or reject.

---
name: review-proposals
description: Use this skill when the CodeLore session briefing says auto review is on, or when the user asks to review the wiki proposals that wait. Approves a proposal that is true to the code and holds the others, with a reason, for the user, through the `codelore` MCP tools.
---

# Review wiki proposals

A proposal is a change to a wiki note that its owner edited by hand. CodeLore does not overwrite such a note: the change waits for a decision. With auto review on, you make that decision for the proposals you can check, and leave the others to the user.

If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session. One exception: `open_project` with another folder in `repo` adds that folder to CodeLore's project list, when the user asks for it.

If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.

Two MCP tools carry the review:

| Tool | Use |
|---|---|
| `get_proposals` | Without `id`, the proposals that wait, one line each; one marked `(held: skip)` was already held for the user. With `id`, one proposal: its diff and, for a retire proposal, the notes it would delete. |
| `decide_proposal` | `approve`, or `hold` with a `reason`. Pass your own model id in `model`. |

## Procedure

1. Call `get_proposals` once for the list. Skip every proposal it marks `(held: skip)`: a reviewer already left it for the user.
2. For each of the others, one at a time, call `get_proposals` with its `id` and read it. Then read the source files the note is about and the note as it is (`read_note`). A proposal you did not check against the code you read is held.
3. Decide it with `decide_proposal`, `model` set to your own model id, the name of the model you run as. It is recorded as `auto review (<model id>)`:
   - **Approve** when the proposed text is true to the code you read and drops none of the owner's words that still hold.
   - **Hold**, with a one-line reason the owner will read, when the proposal removes owner text that is still true, conflicts with what the owner wrote, cannot be checked against the code, or you are unsure.
   - Always hold a retire proposal, a proposal that deletes notes. Say in the reason what you found: whether the code it names is really gone.
4. If `decide_proposal` answers "The user decides proposals: auto review is off. Leave them for the user.", stop at once and decide nothing more. If it answers "Deleting notes always waits for the user: hold this proposal with your reason.", call it again with `hold`.
5. End with one line: N approved, M held.

## Rules

- Never reject a proposal. A proposal you hold waits for the user.
- Never edit a note or a file, and never edit `obsidian/.codelore/`. Decide only through `decide_proposal`.
- Review the proposals the list gave you that are not held; do not go back to the list for more.

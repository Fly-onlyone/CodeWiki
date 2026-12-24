---
description: Decide what happens to the changes that wait for you.
icon: clipboard-check
---

# Review

The Review page lists every change that waits for your decision, and shows the open one next to the list.

![The Review page with three sync proposals in the list, two of them ticked, the buttons Approve 2 and Reject 2, and the open proposal as a diff. Agent and Retire proposals look the same in the list, with their own label.](../.gitbook/assets/review.png)

## Open it

* Press **Review (n)** in the toolbar. The number says how many proposals wait. The button is filled when some do.
* Or press Ctrl+K and choose **Review**.
* A notice **N new reviews in \<project>** has an **Open review** button that opens it too.

When nothing waits, the page says **Nothing waits for review.**

## What waits here

* A note you edited, and the code behind it changed. The text a sync would have written waits as a **Sync** proposal.
* A note you edited, and a coding agent explained it. The agent's text, with its pictures, waits as an **Agent** proposal.
* Notes you wrote yourself about code that is gone. They wait together in one **Retire** proposal.

See [Editing and proposals](editing-and-proposals.md) for why.

## Decide one proposal

Select a proposal in the list. The page shows the change as a diff: what would be removed and what would be added.

* **Approve and write** applies it to the note.
* **Reject** discards it. The same change is not proposed again.

After a decision, the next proposal opens. A notice says what happened, with an **Open note** button.

## Decide several at once

{% stepper %}
{% step %}
### Select the proposals

Click one. Hold Ctrl to add or remove single proposals. Hold Shift to select a range. Or tick the check boxes.
{% endstep %}

{% step %}
### Press the button

The buttons then read **Approve \<n>** and **Reject \<n>**, and act on the ticked rows. With none ticked, they act on the open proposal.
{% endstep %}
{% endstepper %}

A proposal that cannot be decided, for example because it changed since it was proposed, does not stop the others. A notice lists what could not be done.

{% hint style="warning" %}
If you select a sync proposal and an agent proposal for the same note, the page warns you. Only one of them can be written. The other is superseded.
{% endhint %}

## Who decides

By default you decide every proposal. In Settings → Repositories, the card **Proposal review** can change that. See [Settings](settings.md#proposal-review).

### Let an agent review

With **Auto review**, a reviewer agent works for you. When a coding agent with the CodeLore plugin starts a session, it reads the waiting proposals with `get_proposals` and decides them with `decide_proposal`:

* It approves a proposal it can check against the code.
* It holds the others, with its reason. It never rejects one.
* A proposal that deletes notes is always held. The backend refuses an approval of it, whatever the agent says.

A held proposal stays in the list with a **Held** label, and its reason shows under its name. Above its text the page says who held it and why. The next session does not review it again: it waits for you. You decide it as any other. The approvals of an agent are recorded with its name, as **auto review**, and the model it ran.

### Approve everything

With **Approve everything**, CodeLore applies every proposal as soon as it is made, without a review by you or an agent. Deleted notes are deleted too. The Review page then starts with a banner: **Approve everything is on: new proposals are applied without review.**

![The Review page with the banner Approve everything is on at its head](../.gitbook/assets/review-approve-everything.png)

{% hint style="danger" %}
Nobody checks what is written. Turn it back to **Ask me** or **Auto review** when you want to decide again.
{% endhint %}

## Notes about code that is gone

The **Retire** proposal is named **Notes about code that is gone**. It lists each note above its text, with a check box.

* A ticked note is deleted.
* Untick a note to keep it as history.

The red button says what it will do: **Delete 3 notes, keep 1**, for example. **Keep all as history** deletes none. When you untick every note, it is the only button left.

CodeLore deletes only notes that git can bring back. When it can delete none of them, it says why, and the proposal stays. The usual reasons are a wiki with changes that are not committed, and git installed while CodeLore was running: commit the wiki, or restart CodeLore, and approve again.

A note you keep is not proposed again.

## From a terminal

`codelore proposals`, `codelore approve <id>` and `codelore reject <id>` decide one proposal at a time. Deciding several at once is in the app only. For a proposal that deletes notes, `codelore approve <id>` deletes every note it lists. Add `--keep <note path>` to keep a note as history; repeat it for each note. A coding agent decides proposals only under **Auto review**, and never deletes notes.

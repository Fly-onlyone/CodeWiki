---
description: >-
  Find your way around a project's wiki: the map, the sidebar, tabs, search,
  zoom and the details pane.
icon: book-open
---

# Reading notes

Open a project from [Home](home.md) and you land on its **Wiki map**.

![A note in the app: the sidebar at the left, the toolbar and the tabs on top, the note, and the details pane at the right with the outline](../.gitbook/assets/wiki-map.png)

## The parts of the window

| Part                | What it does                                                                                                                                                                                     |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Sidebar** (left)  | Lists the wiki by section: the map, the architecture notes, then a folder for each package. Click a folder to open it, a note to read it. A search icon beside the project's name filters it. **Settings** is at its foot. Ctrl+B hides or shows it. |
| **Toolbar** (top)   | Home, Back, the search box, and the buttons described below.                                                                                                                                     |
| **Tabs**            | Each tab holds a page. See [Tabs](reading-notes.md#tabs).                                                                                                                                        |
| **The note**        | The page you are reading. Links inside it lead to other notes, to symbols and to files. Tab goes from link to link and Enter follows one. Click a diagram to enlarge it.                                                                           |
| **Details** (right) | The note's path and state, who explained it, its outline, and the source files it describes. Ctrl+Alt+B hides or shows it.                                                                       |

## The toolbar

| Button             | What it does                                                                                                                                                     |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Sidebar**        | Hides or shows the sidebar (Ctrl+B).                                                                                                                             |
| **Home**           | Goes to [Home](home.md).                                                                                                                                         |
| **Back**           | Goes to the page before this one (Alt+Left).                                                                                                                     |
| **Open recent**    | Lists up to eight projects you opened before, and **Open folder…**.                                                                                              |
| **Search**         | Searches notes, symbols and files. See [Search](reading-notes.md#search).                                                                                        |
| **Agent view**     | Shows the note as a coding agent reads it. The button then reads **Whole note**. See [Agent view](reading-notes.md#agent-view).                                  |
| **Edit**           | Opens the note in the editor. See [Editing and proposals](editing-and-proposals.md).                                                                             |
| **Ctrl+K**         | Opens the [command palette](command-palette-and-shortcuts.md).                                                                                                   |
| **Graph**          | Opens the [dependency graph](graph.md).                                                                                                                          |
| **Hotspots**       | Lists the files that are both large and often changed.                                                                                                           |
| **Theme**          | Opens the [theme menu](themes.md).                                                                                                                               |
| **Sync**           | Brings the wiki up to date with the code.                                                                                                                        |
| **Review (n)**     | Opens the [Review](review.md) page. The number says how many proposals wait for you.                                                                             |
| **To explain (n)** | Opens the Waiting notes page: the notes that wait for a coding agent to explain them. See [Agent-written notes](../agents/writing-notes.md). Off when none wait. |
| **Details**        | Hides or shows the details pane (Ctrl+Alt+B).                                                                                                                    |

While you edit a note, **Save** and **Discard** take the place of **Edit**. When an update waits, **Update to \<version>** appears too.

In a narrow window, some buttons shrink to icons or to their count, and the **Graph** and **Hotspots** buttons are hidden. The command palette still reaches them. In a note, a table too wide for the page scrolls sideways, so its file names, commands and labels stay whole.

## Search

Type in the search box. After a short pause, a list under the box suggests up to ten notes, symbols and files that match.

* **Down** and **Up** move through the list. Up from the first row returns to the box.
* **Enter** opens the highlighted hit.
* **Enter** with no hit highlighted opens a Search page that lists every hit.

Notes, symbols and files are ranked each among its own kind, then the places are shared: of every five hits, two are notes, two are symbols and one is a file. A kind with no hits left gives its places to the others. A note whose title is the text you typed, or a symbol or file named like it, comes first. Small words such as "of" and "the" do not find anything on their own when the search has other words.

## Tabs

Each tab holds a page and its own history. **+** opens a new tab (Ctrl+T). The cross on a tab closes it (Ctrl+W). It shows when more than one tab is open. Ctrl+Tab moves to the next tab, Ctrl+Shift+Tab to the one before.

{% tabs %}
{% tab title="Open a note in a new tab" %}
* Ctrl+click a note, or middle-click it.
* Right-click a note in the sidebar and choose **Open in new tab**.
{% endtab %}

{% tab title="Close tabs" %}
* Middle-click a tab to close it.
* Right-click a tab and choose **Close**, **Close others**, **Close to the right**, **Close to the left** or **Close all**. The menu offers only what makes sense for that tab.
{% endtab %}

{% tab title="Find a note" %}
Right-click a tab and choose **Reveal in sidebar** to show its note in the sidebar, or **Copy note path** to copy the note's path.
{% endtab %}
{% endtabs %}

To turn tabs off, or to open every note in a tab of its own, use Settings → Appearance → **Tabs**. With tabs off, one view holds every note. With **Open notes in a new tab** on, a note that is already open switches to its tab.

## Zoom

The whole window except its title bar can be made larger or smaller. The levels are 50, 67, 75, 80, 90, 100, 110, 125, 150, 175 and 200 percent. 100 percent is the default.

* Ctrl+wheel, Ctrl+= and Ctrl+- zoom in and out.
* Ctrl+0 goes back to 100 percent.
* Settings → Appearance → **Zoom** sets a level. The palette has **Zoom in**, **Zoom out** and **Reset zoom**.

## Filter the sidebar

The search icon beside the project's name shows a **Filter notes** field. Type in it to leave only the notes whose name holds the text, or whose folder has a word that starts with it. The letters found are marked.

![The sidebar with the Filter notes field, a few letters typed and the matching notes left](../.gitbook/assets/sidebar-filter.png)

* Up and Down move through the notes, and Enter opens one.
* Escape, or the icon, empties the field and hides it.
* Click elsewhere and the field folds away, but the filter stays. The icon stays lit. Click it to bring the field back.

The two buttons after the icon are **Collapse all folders** and **Expand all folders**. The app remembers which folders were open, for each project. Settings → Appearance → Sidebar → **Remember which folders are collapsed** turns that off. The palette has the same commands: **Filter notes**, **Collapse all folders** and **Expand all folders**.

## Find text in a note

Press Ctrl+F. A small card appears at the top right of the note and floats over it. The note gets room above its start as tall as the card, so the title of a note scrolls out from under the card, and a short note moves down by that room.

![The Find card at the top right of a note, with the matches marked and counted](../.gitbook/assets/find-card.png)

Every match is marked and counted. Enter goes to the next match, Shift+Enter to the one before. Escape closes the card.

The note scrolls to the match, also sideways, when it is at the end of a long line of code or in a wide table.

In a narrow pane the card gets smaller. Its field shrinks first. Then the step buttons go, then the counter, until only the field and the close button are left. With more room the counter comes back first, then the step buttons. Enter and Shift+Enter step with or without the buttons. While you edit a note, Ctrl+F searches the source in the editor. **Find in note** in the palette searches the preview.

## The details pane

The pane at the right shows the note's path and state, then who explained it, then its outline and its source files.

On the review page of a narrow window, the details pane makes way for the open proposal, and its toolbar button is off until there is room again. The heading of the queue still says how many proposals wait and how many are selected.

### A note's state

| State                                             | Meaning                                                                                                               |
| ------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| **Generated by CodeLore**                         | Nobody has edited it. An update may rewrite it.                                                                       |
| **Edited by hand — protected**                    | You changed it. An update leaves it alone and sends you a proposal instead.                                           |
| **Source changed — sync to refresh**              | The code behind it changed since it was written. Press **Sync**.                                                      |
| **What it describes is gone from the repository** | The code the note describes was deleted. See [Editing and proposals](editing-and-proposals.md#when-the-code-is-gone). |

Below the state, a line says who explained the note. It reads **Explained by \<agent>**, or says that the facts are written and the note waits for a coding agent. When the code moved on since, the pane says the explanation may be behind and why.

### The outline

The outline lists the note's sections. Click an entry and the note glides to that heading. The entry of the section you are reading is lit.

## Follow the code

A note about a module links to its symbols and files. A symbol page shows the definition, what the symbol uses and what uses it. A file page shows its risk, who owns it, what usually changes with it and what a change to it can reach.

## Diagrams

A diagram in a note can be too small to read in the page. Click it to open it over the window. There, the wheel zooms and a drag moves the diagram.

![The diagram viewer over the window: a small diagram of three boxes, with the zoom buttons, the fit button, the Actual size button and the close button at the top right](../.gitbook/assets/diagram-viewer.png)

| Key or button      | What it does                       |
| ------------------ | ---------------------------------- |
| `+` and `-`        | Zoom in and out.                   |
| `0`                | Fit the diagram to the window.     |
| `1` or Actual size | Show it at its actual size (100%). |
| Esc or the cross   | Close the viewer.                  |

## Pictures and the agent view

A coding agent can add pictures to the notes it explains: boxes joined by arrows, and marked key points. The app draws each picture inside the section it explains. Obsidian and GitHub show the note without it.

### Agent view

**Agent view** shows the note as a coding agent reads it: without its pictures, and without the section **How it works** while CodeLore wrote that section by rule. A line above the note says what is left out. **Whole note** brings the pictures back.

## Reports

The command palette opens the reports: code health, tests, coverage, dead code, documentation drift, ownership, change coupling, security findings, a refactoring plan, decisions, API contracts and the workspace. Each is a page of figures, tables and cards. A project with no coverage report opens **Coverage** without an error. The page lists the places where CodeLore looks for a report. To use a report kept anywhere else in the project, run `codelore coverage --report <file>` once.

![The Coverage page of a project with no report: the places CodeLore looks, and the command codelore coverage --report](../.gitbook/assets/coverage-empty.png)

## Open the wiki elsewhere

The wiki is a folder of Markdown files, so any tool can read it. Open the `obsidian` folder in Obsidian, or browse it on GitHub.

---
description: Run the setup program or unpack the zip, and check that CodeLore started.
icon: download
---

# Install

CodeLore runs on Windows 11, 64-bit. It needs nothing else: no runtime to install first, no git, no account. The installer asks for no administrator rights.

## With the setup program

{% stepper %}
{% step %}
### Download the setup program

Open the [latest release](https://github.com/Fly-onlyone/CodeWiki/releases/latest) and download `CodeLore-<version>-windows-x64-setup.exe`.
{% endstep %}

{% step %}
### Run it

Double-click the file. Windows SmartScreen may show **Windows protected your PC**. Click **More info**, then **Run anyway**.

{% hint style="info" %}
The programs are not signed yet, so SmartScreen warns about them. This is expected.
{% endhint %}
{% endstep %}

{% step %}
### Follow the wizard

The wizard shows three pages: **Ready to Install**, **Preparing** and **Completing**. It does not ask for a folder. It installs to `%LOCALAPPDATA%\Programs\CodeLore`. An installation made by CodeWiki 0.10 or older keeps its folder `Programs\CodeWiki`: the setup program installs there. See [Coming from CodeWiki](coming-from-codewiki.md).

![The first page of the setup wizard, Ready to Install](../.gitbook/assets/setup-wizard.png)

It copies the programs and the plugins there, adds that folder to your user `PATH`, puts **CodeLore** in the Start menu, and adds an entry **CodeLore** to Settings → Apps. If something fails, it says why.
{% endstep %}

{% step %}
### Start CodeLore

**Start CodeLore** is checked on the last page. Leave it checked to open the app. Later, open the Start menu, type **CodeLore** and press Enter. The app opens on [Home](../the-app/home.md).

The app that the last page starts has the `PATH` from before the install. Open a **new** terminal before you use the command line or start a coding agent:

```
codelore --version
```
{% endstep %}
{% endstepper %}

## With the zip instead

The zip does the same, except that it makes no entry in Settings → Apps.

{% stepper %}
{% step %}
### Download the zip

On the same release page, download `CodeLore-<version>-windows-x64.zip`.

The file `CodeLore-<version>-windows-x64.zip.sha256` beside it holds the zip's checksum. To check your download, run this in PowerShell and compare the result with the text in that file:

```powershell
(Get-FileHash -Algorithm SHA256 .\CodeLore-<version>-windows-x64.zip).Hash.ToLower()
```
{% endstep %}

{% step %}
### Unpack it and run `install.cmd`

Right-click the zip, choose **Extract All**, open the folder you get and double-click `install.cmd`.

It installs to the same folder, adds it to your `PATH` and puts **CodeLore** in the Start menu.
{% endstep %}
{% endstepper %}

You can run the setup program over an installation made from the zip.

## What gets installed

| Program            | What it is                                                                   |
| ------------------ | ---------------------------------------------------------------------------- |
| `codelore-app.exe` | The desktop app.                                                             |
| `codelore.exe`     | The command line tool. It also runs the backend that the app and agents use. |
| `codelore-mcp.exe` | The bridge between a coding agent and the backend.                           |

The `plugins` folder holds the plugins for [Claude Code](../agents/claude-code-plugin.md) and [Codex](../agents/codex.md). The license files are there too.

## Where CodeLore keeps things

| What                                                               | Where                              |
| ------------------------------------------------------------------ | ---------------------------------- |
| The programs and the plugins                                       | `%LOCALAPPDATA%\Programs\CodeLore` |
| The index, the logs and the list of repositories                   | `%LOCALAPPDATA%\CodeLore`          |
| Your settings (theme, animations, zoom, recent projects and so on) | `%APPDATA%\CodeLore`               |
| The wiki itself                                                    | `obsidian\` inside each repository |

The wiki lives in your repository, as plain Markdown. You can commit it, read it on GitHub, and open it in Obsidian. The index is only a cache: CodeLore can rebuild it from the repository at any time.

## Uninstall

{% tabs %}
{% tab title="Installed with the setup program" %}
Open Settings → Apps and uninstall **CodeLore**. A running CodeLore is closed for you.

The uninstaller asks whether to delete your data (`%LOCALAPPDATA%\CodeLore`: the search index, the logs and the list of repositories) and your settings (`%APPDATA%\CodeLore`) as well. It keeps them unless you answer **Yes**. The wiki notes in your repositories stay either way.

A silent uninstall (`/VERYSILENT`) keeps them too, unless you add `/PURGEDATA`.

If another program uses a file in the install folder, the uninstall stops and keeps the entry. Close that program and uninstall again. A terminal whose current folder is the install folder leaves the empty folder behind. Delete it afterwards.
{% endtab %}

{% tab title="Installed from the zip" %}
Open `%LOCALAPPDATA%\Programs\CodeLore` and double-click `uninstall.cmd`. Use it only for an installation made from the zip. It stops CodeLore if it is running, and removes the programs, the `PATH` entry and the Start menu shortcut.

Your index, logs and settings stay. To delete them too, run this from a terminal in that folder:

```
uninstall.cmd -PurgeData
```
{% endtab %}
{% endtabs %}

Both ways also remove the **Start with Windows** entry, if you turned it on. The wikis in your repositories are never touched.

; The setup program on the release page: CodeLore-<version>-windows-x64-setup.exe.
;
; It does not copy CodeLore's files itself. It carries the package the zip
; holds, unpacks it to its temporary folder and runs install.ps1 from there;
; its uninstaller runs the installed uninstall.ps1. So the installed folder is
; exactly what install.cmd makes and what self-update expects (uninstall.ps1
; present, install.ps1 absent), plus Inno's unins000.exe and unins000.dat.
; The package also holds the three shims of CodeWiki's old program names
; (codewiki, codewiki-mcp, codewiki-app); install.ps1 copies them too.
;
; CodeWiki 0.10.x was installed by the same AppId into Programs\CodeWiki.
; This setup program takes over that Apps entry and, through UsePreviousAppDir,
; stays in that folder; a new install goes to Programs\CodeLore.
;
; Built by scripts\package.ps1 with Inno Setup 6, which passes:
;   /DAppVersion=<full version, e.g. 0.3.1-rc.1>
;   /DFileVersion=<numeric part, e.g. 0.3.1>
;   /DStage=<absolute path of dist\CodeLore-<version>-windows-x64>
;   /DIcon=<absolute path of crates\codelore-app\resources\codelore.ico>

#ifndef AppVersion
  #error AppVersion is not defined. Build the setup program with scripts\package.ps1, which passes /DAppVersion, /DFileVersion, /DStage and /DIcon to ISCC.
#endif
#ifndef FileVersion
  #error FileVersion is not defined. Build the setup program with scripts\package.ps1, which passes /DAppVersion, /DFileVersion, /DStage and /DIcon to ISCC.
#endif
#ifndef Stage
  #error Stage is not defined. Build the setup program with scripts\package.ps1, which passes /DAppVersion, /DFileVersion, /DStage and /DIcon to ISCC.
#endif
#ifndef Icon
  #error Icon is not defined. Build the setup program with scripts\package.ps1, which passes /DAppVersion, /DFileVersion, /DStage and /DIcon to ISCC.
#endif

[Setup]
; Fixed, so a newer setup program finds and replaces the Apps entry of an
; older one. The registry key is {7DEA7959-917F-46EC-80A8-625E2A9B24F5}_is1
; under HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall; self-update
; writes the new version there. "{{" is a literal "{".
AppId={{7DEA7959-917F-46EC-80A8-625E2A9B24F5}
AppName=CodeLore
AppVersion={#AppVersion}
AppPublisher=CodeLore
VersionInfoVersion={#FileVersion}
; The Apps entry's name; without it Inno shows "CodeLore version <version>".
UninstallDisplayName=CodeLore
UninstallDisplayIcon={app}\codelore-app.exe
SetupIconFile={#Icon}
; Per user, no administrator rights: %LOCALAPPDATA%\Programs\CodeLore, the
; folder install.cmd uses.
PrivilegesRequired=lowest
; DefaultDir: the same rule as install.ps1 (an old copy without an Apps entry).
DefaultDirName={code:DefaultDir}
; An upgrade of CodeWiki 0.10.x stays in its folder, Programs\CodeWiki: with
; the same AppId, Setup reads the folder of the Apps entry and prefers it to
; DefaultDirName, though the folder page is off. (Yes is the default; it is
; written down because the upgrade depends on it.)
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Ready to install, progress, finish: no welcome, folder, Start Menu group or
; licence page (the licence ships as LICENSE). install.ps1 makes the shortcut.
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
; install.ps1 stops a running CodeLore under the install folder itself.
CloseApplications=no
; No Cancel while Inno writes its uninstaller and Apps entry (the Preparing
; page, where install.ps1 runs, has none either): a cancel there would undo
; them and leave install.ps1's installation without its entry.
AllowCancelDuringInstall=no
; One setup program at a time: two would run install.ps1 into the same folder
; at once. The setup program of CodeWiki 0.10.x used CodeWikiSetup, so the two
; also exclude each other (a comma separates the names).
SetupMutex=CodeLoreSetup,CodeWikiSetup
WizardStyle=modern
; The brand's pictures instead of Inno's default art (made by scripts\icon\make-wizard.ps1):
; the large one on the Finish page, the small one top right on the inner pages
; and the uninstaller's pages. One PNG per display scale (100, 125, 150, 200
; and 250 percent); Setup picks the one that fits the image area best.
WizardImageFile=wizard-large-202.png,wizard-large-269.png,wizard-large-336.png,wizard-large-430.png,wizard-large-534.png
WizardSmallImageFile=wizard-small-58.png,wizard-small-77.png,wizard-small-97.png,wizard-small-124.png,wizard-small-159.png
Compression=lzma2
SolidCompression=yes
; package.ps1 passes /O and /F; these keep a compile by hand in dist\ too.
OutputDir=..\..\dist
OutputBaseFilename=CodeLore-{#AppVersion}-windows-x64-setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
; The whole package, never copied by Inno: PrepareToInstall unpacks it to
; {tmp}\pkg and runs install.ps1 from there. First in the list, because with
; solid compression Setup decompresses everything before a file to reach it.
Source: "{#Stage}\*"; DestDir: "{tmp}\pkg"; Flags: dontcopy recursesubdirs

[Run]
; The way the Start Menu shortcut starts it: the app takes a working folder
; that is a repository as the one to open.
Filename: "{app}\codelore-app.exe"; WorkingDir: "{app}"; Description: "Start CodeLore"; Flags: postinstall nowait skipifsilent

[InstallDelete]
; The Start Menu shortcut of CodeWiki 0.10.x: install.ps1 makes CodeLore.lnk
; and deletes it, and this keeps it away whichever way the files get there.
Type: files; Name: "{userappdata}\Microsoft\Windows\Start Menu\Programs\CodeWiki.lnk"

[UninstallDelete]
; Only what CodeLore leaves once uninstall.ps1 has run: the script itself and
; uninstall.cmd. The shims and both Start Menu shortcuts are listed too, in
; case a file of them is left, whichever name it has. uninstall.ps1 has already deleted what a self-update leaves
; (<name>.old, <name>.old2 ... and the .update folder). No wildcard here:
; "*.old???" matches a folder of the user's such as notes.older, and since
; Windows matches short 8.3 names too, configs.oldversion as well.
; Then the folder, only if it is empty: anything else the user put there
; stays. Inno deletes its unins000.exe and unins000.dat itself and tries the
; folder again after that. None of this runs when uninstall.ps1 failed: the
; uninstaller aborts first.
Type: files; Name: "{app}\uninstall.ps1"
Type: files; Name: "{app}\uninstall.cmd"
Type: files; Name: "{app}\codewiki.exe"
Type: files; Name: "{app}\codewiki-mcp.exe"
Type: files; Name: "{app}\codewiki-app.exe"
Type: files; Name: "{userappdata}\Microsoft\Windows\Start Menu\Programs\CodeLore.lnk"
Type: files; Name: "{userappdata}\Microsoft\Windows\Start Menu\Programs\CodeWiki.lnk"
Type: dirifempty; Name: "{app}"

[Code]
// The install folder when no Apps entry names one (UsePreviousAppDir wins when
// there is one): the old Programs\CodeWiki when install.ps1 alone put CodeWiki
// 0.10.x there (uninstall.ps1 is in it) and Programs\CodeLore does not exist,
// else Programs\CodeLore. install.ps1 applies the same rule.
function DefaultDir(Param: String): String;
var
  NewDir, OldDir: String;
begin
  NewDir := ExpandConstant('{userpf}\CodeLore');
  OldDir := ExpandConstant('{userpf}\CodeWiki');
  if FileExists(OldDir + '\uninstall.ps1') and not DirExists(NewDir) then
    Result := OldDir
  else
    Result := NewDir;
end;

// Windows PowerShell 5.1: every Windows that CodeLore runs on has it. In 64-bit
// install mode Exec turns WOW64 file system redirection off, so this is the
// 64-bit PowerShell: the scripts find running CodeLore programs by
// Get-Process ... .Path, which a 32-bit PowerShell cannot read for them.
function PowerShellExe: String;
begin
  Result := ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe');
end;

// A PowerShell single-quoted string, in which nothing is expanded. PowerShell
// takes the typographic quotes U+2018 to U+201B for single quotes too, so
// each is doubled like ' (a profile folder O'Neil written with U+2019).
function Quoted(const S: String): String;
var
  Text: String;
begin
  Text := S;
  StringChangeEx(Text, '''', '''''', True);
  StringChangeEx(Text, #$2018, #$2018#$2018, True);
  StringChangeEx(Text, #$2019, #$2019#$2019, True);
  StringChangeEx(Text, #$201A, #$201A#$201A, True);
  StringChangeEx(Text, #$201B, #$201B#$201B, True);
  Result := '''' + Text + '''';
end;

// Runs Script -Target Target, then Switches (such as -PurgeData, or ''),
// hidden and waits for it. Everything the script prints, and the error that
// stopped it, goes to LogFile (UTF-8) and comes back in Output. True when the
// script ran to its end.
//
// -Command, not -File: with -File the redirection would reach the script as
// an argument. A script that throws is not caught by *>, so catch appends
// its error to the log and the exit code says it failed.
function RunScript(const Script, Target, Switches, LogFile: String; var Output: String): Boolean;
var
  Command: String;
  ResultCode, I: Integer;
  Lines: TArrayOfString;
begin
  DeleteFile(LogFile);
  Command :=
    '$PSDefaultParameterValues[''Out-File:Encoding''] = ''utf8''; ' +
    'try { & ' + Quoted(Script) + ' -Target ' + Quoted(Target) + ' ' + Switches + ' *> ' + Quoted(LogFile) + ' } ' +
    'catch { $_.ToString() | Out-File -Append -LiteralPath ' + Quoted(LogFile) + '; exit 1 }';
  Log('Running ' + Script + ' -Target ' + Target + ' ' + Switches);
  if not Exec(PowerShellExe, '-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "' + Command + '"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    Output := 'Windows PowerShell could not be started: ' + SysErrorMessage(ResultCode);
    Log(Output);
    Result := False;
    Exit;
  end;
  Output := '';
  if LoadStringsFromFile(LogFile, Lines) then
    for I := 0 to GetArrayLength(Lines) - 1 do
      Output := Output + Lines[I] + #13#10;
  Output := Trim(Output);
  Log(Format('PowerShell exit code %d; output:', [ResultCode]) + #13#10 + Output);
  if (ResultCode <> 0) and (Output = '') then
    Output := Format('PowerShell ended with exit code %d and printed nothing.', [ResultCode]);
  Result := ResultCode = 0;
end;

// Before Inno writes its uninstaller and Apps entry. A non-empty result stops
// Setup on the Preparing to Install page with that message (exit code 7).
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Output: String;
begin
  // Only the folders install.cmd uses: Programs\CodeLore, and Programs\CodeWiki
  // where CodeWiki 0.10.x was installed. /DIR=, a /LOADINF file's Dir= or an
  // older entry's folder could name another one, and uninstall.ps1 deletes
  // LICENSE, NOTICE, plugins, cuda and *.old* from it: there, the user's own.
  if (CompareText(ExpandConstant('{app}'), ExpandConstant('{userpf}\CodeLore')) <> 0) and
     (CompareText(ExpandConstant('{app}'), ExpandConstant('{userpf}\CodeWiki')) <> 0) then
  begin
    Result := 'CodeLore installs only to ' + ExpandConstant('{userpf}\CodeLore') + ' (or, over CodeWiki 0.10.x, ' +
      ExpandConstant('{userpf}\CodeWiki') + ').';
    Exit;
  end;
  Result := '';
  try
    // Matched against the unexpanded DestDir; files land in {tmp}\pkg with
    // their subfolders (plugins\...).
    ExtractTemporaryFiles('{tmp}\pkg\*');
  except
    Result := 'CodeLore could not be installed:' + #13#10 + GetExceptionMessage;
    Exit;
  end;
  if not RunScript(ExpandConstant('{tmp}\pkg\install.ps1'), ExpandConstant('{app}'), '',
    ExpandConstant('{tmp}\install.log'), Output) then
    Result := 'CodeLore could not be installed:' + #13#10 + Output;
end;

// Whether the command line holds a switch such as /PURGEDATA, in any case.
function HasSwitch(const Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
    begin
      Result := True;
      Exit;
    end;
end;

// Whether to delete the data and settings too (uninstall.ps1 -PurgeData):
// /PURGEDATA on the command line says so, for a silent uninstall as well.
// Without it an uninstall the user watches asks, with No as the default; a
// silent one keeps them, as uninstall.cmd without -PurgeData does.
function WantsPurge: Boolean;
begin
  Result := HasSwitch('/PURGEDATA');
  if Result or UninstallSilent then
    Exit;
  Result := MsgBox('Delete your CodeLore data and settings as well?' + #13#10#13#10 +
    'Data: ' + ExpandConstant('{localappdata}\CodeLore') + ' or, from CodeWiki 0.10.x, ' + ExpandConstant('{localappdata}\CodeWiki') +
    ' (the search index, the logs and the list of repositories)' + #13#10 +
    'Settings: ' + ExpandConstant('{userappdata}\CodeLore') + ' or ' + ExpandConstant('{userappdata}\CodeWiki') + #13#10#13#10 +
    'The wiki notes in your repositories stay either way. Choose No to keep the data and settings for a later install.',
    mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
end;

// When uninstall.ps1 fails, Abort here stops the uninstaller before it
// deletes anything more: the Apps entry stays, the exit code is not 0, and
// the user can close what holds a file and uninstall again.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Output, Switches: String;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  Switches := '';
  if WantsPurge then
    Switches := '-PurgeData';
  if not RunScript(ExpandConstant('{app}\uninstall.ps1'), ExpandConstant('{app}'), Switches,
    ExpandConstant('{tmp}\uninstall.log'), Output) then
  begin
    if not UninstallSilent then
      MsgBox('CodeLore could not be uninstalled:' + #13#10 + Output, mbError, MB_OK);
    Abort;
  end;
end;

# UI test: drives the native menu bar via WM_COMMAND and checks results on disk,
# clipboard and window title. Run: powershell -File scripts\menu_test.ps1
# (Keyboard shortcuts can't be injected reliably; their mapping is unit-tested.)
Set-Location (Split-Path $PSScriptRoot -Parent)
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public class M {
  [DllImport("user32.dll")] public static extern IntPtr GetMenu(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr m, int pos);
  [DllImport("user32.dll")] public static extern uint GetMenuItemID(IntPtr m, int pos);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr m, uint id, StringBuilder s, int n, uint flags);
  [DllImport("user32.dll")] public static extern uint GetMenuState(IntPtr m, uint id, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static List<IntPtr> Dialogs(uint pid) {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      var sb = new StringBuilder(64); GetClassNameW(h, sb, 64);
      if (p == pid && sb.ToString() == "#32770" && IsWindowVisible(h)) list.Add(h); return true; }, IntPtr.Zero);
    return list;
  }
  public static string Text(IntPtr h) { var sb = new StringBuilder(256); GetWindowTextW(h, sb, 256); return sb.ToString(); }
}
"@
$Dash = [string][char]0x2014   # em dash used in titles
$B = [string][char]0x25CF   # "modified" bullet
$results = New-Object System.Collections.ArrayList
function Check($name, $ok, $detail = "") { [void]$results.Add(("{0}  {1}  {2}" -f $(if ($ok) { "PASS" } else { "FAIL" }), $name, $detail)) }

$dir = Join-Path $env:TEMP "lite-editor-ui-test"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dir | Out-Null
$file = Join-Path $dir "sample.txt"
$original = "original line 1`r`noriginal line 2`r`n"
[IO.File]::WriteAllText($file, $original)

$p = Start-Process target\release\lite-editor.exe -ArgumentList "--renderer", "cpu", "--no-restore", "`"$dir`"", "`"$file`"" -PassThru
Start-Sleep 3; $p.Refresh(); $h = $p.MainWindowHandle
[M]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0003) | Out-Null

# Enumerate the menu bar.
$bar = [M]::GetMenu($h)
$ids = @{}
$listing = @()
for ($i = 0; $i -lt [M]::GetMenuItemCount($bar); $i++) {
  $sb = New-Object Text.StringBuilder 128; [void][M]::GetMenuStringW($bar, [uint32]$i, $sb, 128, 0x400)
  $listing += $sb.ToString()
  $sub = [M]::GetSubMenu($bar, $i)
  for ($j = 0; $j -lt [M]::GetMenuItemCount($sub); $j++) {
    $sb = New-Object Text.StringBuilder 128; [void][M]::GetMenuStringW($sub, [uint32]$j, $sb, 128, 0x400)
    $parts = $sb.ToString() -split "`t"
    if ($parts[0]) {
      $listing += "    {0,-22} {1}" -f $parts[0], $(if ($parts.Count -gt 1) { $parts[1] })
      $ids[$parts[0] -replace '&', ''] = [M]::GetMenuItemID($sub, $j)
    } else { $listing += "    ----" }
  }
}

function Title { $p.Refresh(); $p.MainWindowTitle }
# Poll up to 3 s for the window title to become `$want`.
function TitleIs($want) { for ($t = 0; $t -lt 30; $t++) { if ((Title) -eq $want) { return $true }; Start-Sleep -Milliseconds 100 }; return $false }
function Cmd($label) { [M]::PostMessage($h, 0x0111, [IntPtr][int]$ids[$label], [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 700; $p.Refresh() }
function Grayed($label) { ([M]::GetMenuState($bar, [uint32]$ids[$label], 0) -band 0x3) -ne 0 }
# Wait (up to 5 s) for a message box with buttons to appear; returns its handles.
function WaitDialog {
  for ($t = 0; $t -lt 50; $t++) {
    $found = @()
    foreach ($w in [M]::Dialogs([uint32]$p.Id)) {
      if ([M]::Text($w) -ne "" -and ([M]::GetDlgItem($w, 2) -ne [IntPtr]::Zero -or [M]::GetDlgItem($w, 7) -ne [IntPtr]::Zero)) { $found += $w }
    }
    if ($found.Count) { return ,$found }
    Start-Sleep -Milliseconds 100
  }
  return ,@()
}
# Click a message-box button (2 = OK/Cancel, 6 = Yes, 7 = No) and wait for the box to close.
function Press($id) {
  foreach ($w in (WaitDialog)) { [M]::PostMessage([M]::GetDlgItem($w, $id), 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  for ($t = 0; $t -lt 50 -and @([M]::Dialogs([uint32]$p.Id)).Count; $t++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 300; $p.Refresh()
}
function Clip { [System.Windows.Forms.Clipboard]::GetText() -replace "`r`n", "`n" }

Check "menu bar attached" ($bar -ne [IntPtr]::Zero)
Check "menus File/Edit/About" (($listing -join "|") -match '&File.*&Edit.*&About')
Check "26 commands in menus" ($ids.Count -eq 26) $ids.Count
Check "Undo grayed at start" (Grayed "Undo")
Check "Next Tab grayed with 1 tab" (Grayed "Next Tab")
Check "title shows file and folder" ((Title) -eq "sample.txt $Dash lite-editor-ui-test $Dash Lite Editor") (Title)

# Select All + Copy
[System.Windows.Forms.Clipboard]::SetText("x")
Cmd "Select All"; Cmd "Copy"
Check "Select All + Copy" ((Clip) -eq ($original -replace "`r`n", "`n"))

# Paste replaces the selection
[System.Windows.Forms.Clipboard]::SetText("PASTED")
Cmd "Select All"; Cmd "Paste"
Check "Paste marks modified" ((Title).StartsWith("$B sample.txt")) (Title)
Check "Undo enabled after edit" (-not (Grayed "Undo"))

# Save
Cmd "Save"; Start-Sleep -Milliseconds 500
Check "Save writes file" ([IO.File]::ReadAllText($file) -eq "PASTED")
Check "Save clears modified" ((Title) -eq "sample.txt $Dash lite-editor-ui-test $Dash Lite Editor") (Title)

# Undo / Redo
Cmd "Undo"
Check "Undo marks modified" ((Title).StartsWith($B)) (Title)
Check "Redo enabled after undo" (-not (Grayed "Redo"))
Cmd "Save"; Start-Sleep -Milliseconds 500
Check "Undo restored original text (CRLF kept)" ([IO.File]::ReadAllText($file) -eq $original)
Cmd "Redo"; Cmd "Save"; Start-Sleep -Milliseconds 500
Check "Redo re-applies paste" ([IO.File]::ReadAllText($file) -eq "PASTED")

# Cut
Cmd "Select All"; Cmd "Cut"
Check "Cut copies selection" ((Clip) -eq "PASTED")
Cmd "Save"; Start-Sleep -Milliseconds 500
Check "Cut removes selection" ([IO.File]::ReadAllText($file) -eq "")

# Indent / Outdent multi-line selection (works regardless of Spaces/Tabs setting)
[System.Windows.Forms.Clipboard]::SetText("alpha`r`nbeta`r`n")
Cmd "Paste"; Cmd "Select All"; Cmd "Indent Line"; Cmd "Save"; Start-Sleep -Milliseconds 500
$indented = [IO.File]::ReadAllText($file)
Check "Indent Line indents selected lines" ($indented -match "^[ \t]+alpha\r\n[ \t]+beta\r\n$") ($indented -replace "`r`n", '\n')
Cmd "Outdent Line"; Cmd "Save"; Start-Sleep -Milliseconds 500
$outdented = [IO.File]::ReadAllText($file)
Check "Outdent Line restores selected lines" ($outdented -eq "alpha`r`nbeta`r`n") ($outdented -replace "`r`n", '\n')
Cmd "Format Document"
Check "Format Document on plain text keeps file clean" (-not (Title).StartsWith($B)) (Title)
Cmd "Select All"; Cmd "Cut"; Cmd "Save"; Start-Sleep -Milliseconds 500

# About menu
Cmd "About Lite Editor"; $d = WaitDialog
Check "About dialog opens" ($d.Count -eq 1 -and [M]::Text($d[0]) -eq "About Lite Editor")
Press 2
Cmd "Keyboard Shortcuts"; $d = WaitDialog
Check "Shortcuts dialog opens" ($d.Count -eq 1 -and [M]::Text($d[0]) -eq "Keyboard Shortcuts")
Press 2

# Tabs: New File opens a second tab without discarding dirty sample.txt; Next/Previous Tab switches; Close File prompts
[System.Windows.Forms.Clipboard]::SetText("dirty")
Cmd "Paste"
Cmd "New File"
Check "New File opens Untitled tab" (TitleIs "Untitled $Dash lite-editor-ui-test $Dash Lite Editor") (Title)
Check "Next Tab enabled with 2 tabs" (-not (Grayed "Next Tab"))
Cmd "Previous Tab"
Check "Previous Tab returns to dirty sample.txt" (TitleIs "$B sample.txt $Dash lite-editor-ui-test $Dash Lite Editor") (Title)
Cmd "Close File"; $d = WaitDialog
Check "Close File prompts when modified" ($d.Count -eq 1)
Press 7
Check "No discards, switches back to Untitled" (TitleIs "Untitled $Dash lite-editor-ui-test $Dash Lite Editor") (Title)
Check "Next Tab grayed after closing to 1 tab" (Grayed "Next Tab")
Check "file untouched by discard" ([IO.File]::ReadAllText($file) -eq "")

# Close Folder closes all open tabs (including dirty ones after prompt) and clears explorer
Cmd "New File"
[System.Windows.Forms.Clipboard]::SetText("dirty-in-folder")
Cmd "Paste"
Check "Multiple tabs open before Close Folder" (-not (Grayed "Next Tab"))
Cmd "Close Folder"; $d = WaitDialog
Check "Close Folder prompts on dirty tab" ($d.Count -eq 1)
Press 7
Check "Close Folder" (TitleIs "Untitled $Dash Lite Editor") (Title)
Check "Close Folder closes all tabs" (Grayed "Next Tab")
Check "Close Folder grayed after" (Grayed "Close Folder")

# Window close button with changes -> Cancel
Cmd "Paste"
$p.CloseMainWindow() | Out-Null; $d = WaitDialog
Check "Close button prompts when modified" ($d.Count -eq 1)
Press 2
$p.Refresh(); Check "Cancel keeps app open" (-not $p.HasExited)

# Exit -> No -> exits
Cmd "Exit"
Press 7
Start-Sleep 1; $p.Refresh()
Check "Exit (discard) closes app" $p.HasExited
if (-not $p.HasExited) { Stop-Process $p.Id }

"=== Menu"
$listing
"=== Results"
$results
"{0} passed, {1} failed" -f @($results | Where-Object { $_ -like "PASS*" }).Count, @($results | Where-Object { $_ -like "FAIL*" }).Count
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue

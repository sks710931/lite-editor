param([string]$Exe = "target\release\lite-editor.exe", [int]$Wait = 6)
$p = Start-Process $Exe -PassThru
Start-Sleep $Wait
$p.Refresh()
if ($p.HasExited) { "EXITED code=$($p.ExitCode)"; exit 1 }
"{0}: WorkingSet={1:N1}MB Private={2:N1}MB Title='{3}'" -f $Exe, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), $p.MainWindowTitle
Stop-Process $p.Id

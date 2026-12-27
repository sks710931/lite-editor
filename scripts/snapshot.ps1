param([string]$Exe = "target\release\lite-editor.exe", [string]$Out = "scratch.png", [string[]]$AppArgs = @())
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
public struct R { public int L, T, Ri, B; } }
"@
$p = if ($AppArgs) { Start-Process $Exe -ArgumentList $AppArgs -PassThru } else { Start-Process $Exe -PassThru }
Start-Sleep 4; $p.Refresh(); $h = $p.MainWindowHandle
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
$r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null
$bmp = New-Object Drawing.Bitmap ($r.Ri - $r.L), ($r.B - $r.T)
$g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
[W]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
$bmp.Save($Out); $p.Refresh()
"normal:    WS={0:N1}MB Private={1:N1}MB" -f ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB)
[W]::ShowWindow($h, 3) | Out-Null; Start-Sleep 3; $p.Refresh()
"maximized: WS={0:N1}MB Private={1:N1}MB" -f ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB)
Stop-Process $p.Id

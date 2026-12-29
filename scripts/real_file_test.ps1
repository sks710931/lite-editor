# End-to-end regression & memory check using real-world log file testdata\librechatlog.txt.
# Exercises opening, scrolling past emoji lines, Go to Line, selection scrolling, and Ctrl+F Find.
# Usage: powershell -File scripts\real_file_test.ps1 [-Renderers cpu,gpu]
param([string[]]$Renderers = @("cpu", "gpu"))

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "target\release\lite-editor.exe"
$file = Join-Path $root "testdata\librechatlog.txt"
$maxFindDeltaMb = 120.0

if (-not (Test-Path $file)) {
    Write-Output "SKIP: $file not found"
    exit 0
}
if (-not (Test-Path $exe)) {
    throw "Release binary not found at $exe (run cargo build --release first)"
}

Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class RealFileWin32 {
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, int data, UIntPtr extra);
    public struct POINT { public int X, Y; }
}
"@

function Assert-Alive($proc, $label, $errPath) {
    $proc.Refresh()
    if ($proc.HasExited) {
        Write-Output "FAIL  [$label] crashed with ExitCode=$($proc.ExitCode)"
        if (Test-Path $errPath) { Get-Content $errPath }
        exit 1
    }
}

function Scroll-Wheel($delta, $count) {
    for ($i = 0; $i -lt $count; $i++) {
        [RealFileWin32]::mouse_event(0x0800, 0, 0, $delta, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 30
    }
}

$failed = 0
foreach ($renderer in $Renderers) {
    $tmpOut = Join-Path $env:TEMP "le-real-$renderer-out.txt"
    $tmpErr = Join-Path $env:TEMP "le-real-$renderer-err.txt"
    Remove-Item $tmpOut, $tmpErr -ErrorAction SilentlyContinue

    $p = Start-Process $exe -ArgumentList "--renderer", $renderer, "--no-restore", "`"$file`"" `
        -RedirectStandardOutput $tmpOut -RedirectStandardError $tmpErr -PassThru
    try {
        for ($t = 0; $t -lt 150; $t++) {
            Start-Sleep -Milliseconds 100
            $p.Refresh()
            if ($p.HasExited) { Assert-Alive $p "$renderer startup" $tmpErr }
            if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -like "*librechatlog*") { break }
        }
        Start-Sleep -Milliseconds 800
        Assert-Alive $p "$renderer after open" $tmpErr
        $openWs = $p.WorkingSet64 / 1MB

        $h = $p.MainWindowHandle
        [RealFileWin32]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0003) | Out-Null
        [RealFileWin32]::SetForegroundWindow($h) | Out-Null
        Start-Sleep -Milliseconds 300

        $pt = New-Object RealFileWin32+POINT
        $pt.X = 550; $pt.Y = 360
        [RealFileWin32]::ClientToScreen($h, [ref]$pt) | Out-Null
        [RealFileWin32]::SetCursorPos($pt.X, $pt.Y) | Out-Null
        [RealFileWin32]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        [RealFileWin32]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 250

        # Scroll through emoji lines (441-503), then jump around and scroll past cursor lines.
        Scroll-Wheel -360 30
        Assert-Alive $p "$renderer scroll emojis" $tmpErr

        [System.Windows.Forms.SendKeys]::SendWait("^g")
        Start-Sleep -Milliseconds 250
        [System.Windows.Forms.SendKeys]::SendWait("485{ENTER}")
        Start-Sleep -Milliseconds 350
        Scroll-Wheel -360 20
        Scroll-Wheel 360 25
        Assert-Alive $p "$renderer goto 485 + scroll" $tmpErr

        [System.Windows.Forms.SendKeys]::SendWait("^g")
        Start-Sleep -Milliseconds 250
        [System.Windows.Forms.SendKeys]::SendWait("100000{ENTER}")
        Start-Sleep -Milliseconds 350
        Scroll-Wheel -360 15
        Scroll-Wheel 360 30
        Assert-Alive $p "$renderer goto 100000 + scroll" $tmpErr

        [System.Windows.Forms.SendKeys]::SendWait("^g")
        Start-Sleep -Milliseconds 250
        [System.Windows.Forms.SendKeys]::SendWait("366477{ENTER}")
        Start-Sleep -Milliseconds 350
        Scroll-Wheel 360 20
        Assert-Alive $p "$renderer goto end + scroll" $tmpErr

        # Drag-select and scroll away.
        [RealFileWin32]::SetCursorPos($pt.X, $pt.Y) | Out-Null
        [RealFileWin32]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        [RealFileWin32]::SetCursorPos($pt.X + 120, $pt.Y + 60) | Out-Null
        [RealFileWin32]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 200
        Scroll-Wheel 360 30
        Assert-Alive $p "$renderer select + scroll" $tmpErr
        $preFindWs = $p.WorkingSet64 / 1MB

        # Open Find near bottom of file and scroll with Find active (regression guard for R1).
        [System.Windows.Forms.SendKeys]::SendWait("^f")
        Start-Sleep -Milliseconds 250
        [System.Windows.Forms.SendKeys]::SendWait("error{ENTER}")
        Start-Sleep -Milliseconds 800
        Scroll-Wheel -360 15
        Start-Sleep -Milliseconds 400
        Assert-Alive $p "$renderer find + scroll" $tmpErr
        $postFindWs = $p.WorkingSet64 / 1MB
        $findDelta = $postFindWs - $preFindWs

        [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
        Start-Sleep -Milliseconds 200
        Assert-Alive $p "$renderer close find" $tmpErr

        $errText = if (Test-Path $tmpErr) { Get-Content $tmpErr -Raw } else { "" }
        if ($errText) {
            Write-Output "FAIL  [$renderer] non-empty stderr: $errText"
            $failed++
        } elseif ($findDelta -gt $maxFindDeltaMb) {
            Write-Output ("FAIL  [{0}] Find+scroll WS delta {1:N1} MB > {2:N1} MB (open={3:N1}, preFind={4:N1}, postFind={5:N1})" -f $renderer.ToUpper(), $findDelta, $maxFindDeltaMb, $openWs, $preFindWs, $postFindWs)
            $failed++
        } else {
            Write-Output ("PASS  [{0}] open={1:N1} MB  preFind={2:N1} MB  postFind={3:N1} MB  findDelta={4:+0.0;-0.0} MB" -f $renderer.ToUpper(), $openWs, $preFindWs, $postFindWs, $findDelta)
        }
    } finally {
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
        Start-Sleep -Milliseconds 300
    }
}

if ($failed -gt 0) { exit 1 }

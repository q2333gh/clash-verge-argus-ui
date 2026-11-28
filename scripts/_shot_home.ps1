$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$code=@'
using System;using System.Runtime.InteropServices;
public class Win32ShotH{
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int c);
 [DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr hdc,uint f);
 public struct RECT{public int L,T,R,B;}
}
'@
try{[void][Win32ShotH]}catch{Add-Type $code}
$p=Get-Process cvau|Where-Object{$_.MainWindowHandle -ne 0}|Select-Object -First 1
if(-not $p){throw 'no cvau'}
$h=$p.MainWindowHandle
[void][Win32ShotH]::ShowWindow($h,9)
[void][Win32ShotH]::SetForegroundWindow($h)
Start-Sleep -Milliseconds 600
$r=New-Object Win32ShotH+RECT
[void][Win32ShotH]::GetWindowRect($h,[ref]$r)
$w=$r.R-$r.L;$ht=$r.B-$r.T
$bmp=New-Object System.Drawing.Bitmap $w,$ht
$g=[System.Drawing.Graphics]::FromImage($bmp)
$hdc=$g.GetHdc()
$ok=[Win32ShotH]::PrintWindow($h,$hdc,2)
$g.ReleaseHdc($hdc)
if(-not $ok){$g.CopyFromScreen($r.L,$r.T,0,0,(New-Object System.Drawing.Size($w,$ht)))}
$g.Dispose()
$path='X:\code\clash-verge-argus-ui\docs\screenshots\latest.png'
New-Item -ItemType Directory -Force -Path (Split-Path $path)|Out-Null
$bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output "OK $($w)x$($ht) print=$ok -> $path len=$((Get-Item $path).Length)"

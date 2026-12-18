use std::process::{Child, Command};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// A native Win32 full-screen, click-through animated blue glow overlay + cursor halo shown while the AI is in control.
pub struct GlowOverlay {
    child: Option<Child>,
}

impl GlowOverlay {
    pub fn new() -> Self {
        Self { child: None }
    }

    pub fn start(&mut self) {
        if self.child.is_some() {
            return;
        }
        let ps_script = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$code = @"
using System;
using System.Runtime.InteropServices;
public class Win32Glow {
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr hWnd, int nIndex);
    [DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);
}
"@
Add-Type -TypeDefinition $code
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$form.TopMost = $true
$form.ShowInTaskbar = $false
$keyColor = [System.Drawing.Color]::FromArgb(1, 1, 1)
$form.BackColor = $keyColor
$form.TransparencyKey = $keyColor
$form.GetType().GetProperty('DoubleBuffered', [System.Reflection.BindingFlags]'Instance,NonPublic').SetValue($form, $true, $null)
$script:phase = 0.0
$form.Add_Shown({
    $ex = [Win32Glow]::GetWindowLong($form.Handle, -20)
    [Win32Glow]::SetWindowLong($form.Handle, -20, $ex -bor 0x80000 -bor 0x20 -bor 0x80) | Out-Null
})
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 33
$timer.Add_Tick({
    $script:phase += 0.15
    $form.Invalidate()
})
$timer.Start()
$form.Add_Paint({
    param($s, $e)
    $g = $e.Graphics
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $w = $form.ClientSize.Width
    $h = $form.ClientSize.Height
    $pulse = ([Math]::Sin($script:phase) * 0.5 + 0.5)

    # Thin, clean pulsing blue/cyan screen edge glow
    $cOuter = [System.Drawing.Color]::FromArgb(255, 29, 78, [int](180 + $pulse * 75))
    $cMid   = [System.Drawing.Color]::FromArgb(255, 56, 189, 248)
    $cCore  = [System.Drawing.Color]::FromArgb(255, 186, 230, 253)

    $pOuter = New-Object System.Drawing.Pen($cOuter, 5)
    $pMid   = New-Object System.Drawing.Pen($cMid, 2.5)
    $pCore  = New-Object System.Drawing.Pen($cCore, 1.2)
    $g.DrawRectangle($pOuter, 2, 2, $w - 5, $h - 5)
    $g.DrawRectangle($pMid, 1, 1, $w - 3, $h - 3)
    $g.DrawRectangle($pCore, 0, 0, $w - 1, $h - 1)

    # Pulsing AI-control halo around the mouse cursor
    $pt = $form.PointToClient([System.Windows.Forms.Cursor]::Position)
    $rOuter = [int](20 + $pulse * 6)
    $rInner = [int](12 + $pulse * 3)
    $g.DrawEllipse($pOuter, $pt.X - $rOuter, $pt.Y - $rOuter, $rOuter * 2, $rOuter * 2)
    $g.DrawEllipse($pCore,  $pt.X - $rInner, $pt.Y - $rInner, $rInner * 2, $rInner * 2)

    $pOuter.Dispose()
    $pMid.Dispose()
    $pCore.Dispose()
})
[System.Windows.Forms.Application]::Run($form)
"#;
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps_script]);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        if let Ok(child) = cmd.spawn() {
            self.child = Some(child);
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for GlowOverlay {
    fn drop(&mut self) {
        self.stop();
    }
}

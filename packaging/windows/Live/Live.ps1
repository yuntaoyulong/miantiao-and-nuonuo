[CmdletBinding()]
param(
    [ValidateSet('Run','Stop','EnableStartup','DisableStartup','Uninstall')]
    [string] $Action = 'Run'
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$eventName = "Local\PawSprint.Live.$sid"
$signal = $null
try {
    if ($Action -eq 'Stop' -or $Action -eq 'Uninstall') {
        [Threading.EventWaitHandle]$previous = $null
        if ([Threading.EventWaitHandle]::TryOpenExisting($eventName, [ref]$previous)) {
            try { $null = $previous.Set() } finally { $previous.Dispose() }
        }
    }
    if ($Action -in @('EnableStartup','DisableStartup','Uninstall')) {
        $folder = [Environment]::GetFolderPath('Startup')
        $link = Join-Path $folder 'PawSprint Live.lnk'
        $target = Join-Path $PSScriptRoot 'Launch.cmd'
        if ($Action -eq 'EnableStartup' -or [IO.File]::Exists($link)) {
            $shell = New-Object -ComObject WScript.Shell
            $shortcut = $shell.CreateShortcut($link)
            if ([IO.File]::Exists($link) -and $shortcut.TargetPath -ne $target) {
                Write-Warning '登录启动目录中有其他路径的同名快捷方式，已保留。'
                exit 0
            }
            if ($Action -eq 'EnableStartup') {
                $shortcut.TargetPath = $target
                $shortcut.WorkingDirectory = $PSScriptRoot
                $shortcut.WindowStyle = 7
                $shortcut.Save()
            } else { [IO.File]::Delete($link) }
        }
    }
    if ($Action -ne 'Run') { exit 0 }
    $created = $false
    $signal = [Threading.EventWaitHandle]::new($false, [Threading.EventResetMode]::ManualReset, $eventName, [ref]$created)
    if (!$created) { exit 0 }
    $image = Join-Path $PSScriptRoot 'cats.png'
    if (![IO.File]::Exists($image)) { throw '缺少 cats.png，请完整解压 Windows 安装包。' }
    Add-Type -AssemblyName System.Windows.Forms
    $source = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'PawSprintLive.cs'))
    Add-Type -TypeDefinition $source -ReferencedAssemblies 'System.Windows.Forms.dll','System.Drawing.dll','System.dll'
    [PawSprint.Live]::Run($image, $signal)
} catch {
    if ($Action -eq 'Run') {
        Add-Type -AssemblyName System.Windows.Forms
        $null = [Windows.Forms.MessageBox]::Show($_.Exception.Message, 'PawSprint Live')
    } else {
        Write-Error $_
    }
    exit 1
} finally {
    if ($signal) { $signal.Dispose() }
}

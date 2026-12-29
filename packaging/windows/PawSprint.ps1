# Windows PowerShell 5.1+; changes affect the current user only.
[CmdletBinding()]
param(
    [ValidateSet('Install','Uninstall')][string]$Action = 'Install',
    [ValidateSet(32,48,64,96)][int]$Size = 64
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# Control Panel uses this order for the comma-separated pointer scheme.
$roles = [ordered]@{
    Arrow='default'; Help='help'; AppStarting='progress'; Wait='wait'
    Crosshair='crosshair'; IBeam='text'; NWPen='pencil'; No='not-allowed'
    SizeNS='ns-resize'; SizeWE='ew-resize'; SizeNWSE='nwse-resize'
    SizeNESW='nesw-resize'; SizeAll='move'; UpArrow='up-arrow'; Hand='pointer'
    Pin='location'; Person='person'
}
$scheme = 'PawSprint'
$base = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'PawSprint\Windows'
$store = Join-Path $base 'original.json'
$names = @($roles.Keys) + @('', 'Scheme Source', 'Schemes:PawSprint')
if ($Action -eq 'Uninstall' -and ![IO.File]::Exists($store)) {
    Write-Host '此账户未安装 PawSprint，未更改鼠标设置。'
    exit 0
}
if ($base.Contains(',')) { throw '本地应用目录含逗号，无法保存 Windows 指针方案。可用鼠标属性手动选择 .ani。' }
$null = [IO.Directory]::CreateDirectory($base)
foreach ($dir in @((Split-Path $base -Parent), $base)) {
    if (([IO.File]::GetAttributes($dir) -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw '安装位置是重解析点，已停止操作。'
    }
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class PawSprintNative {
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    public static extern IntPtr LoadCursorFromFile(string file);
    [DllImport("user32.dll")]
    public static extern bool DestroyCursor(IntPtr cursor);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    public static extern bool SystemParametersInfo(uint action, uint param, IntPtr data, uint flags);
}
'@

function Refresh-PawSprint {
    if (![PawSprintNative]::SystemParametersInfo(0x57, 0, [IntPtr]::Zero, 0)) {
        throw 'Windows 未能刷新指针。'
    }
}
function Read-PawSprintState {
    foreach ($label in $names) {
        $key = $cursors; $name = $label
        if ($label -eq 'Schemes:PawSprint') { $key = $schemes; $name = $scheme }
        $kind = 'Missing'; $value = $null
        if ($key.GetValueNames() -contains $name) {
            $kind = $key.GetValueKind($name).ToString()
            if ($kind -notin @('DWord','String','ExpandString')) { throw "无法备份此指针类型 $label" }
            $value = $key.GetValue($name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        }
        [pscustomobject]@{ Label=$label; Kind=$kind; Value=$value }
    }
}
function Restore-PawSprintState($data, [bool]$ownedOnly) {
    if ($data.Count -ne $names.Count) { throw '指针备份不完整。' }
    $activeName = [string]$cursors.GetValue('', '')
    $wasActive = $activeName -eq $scheme
    $anotherSavedScheme = !$wasActive -and $activeName -and ($schemes.GetValueNames() -contains $activeName)
    for ($i=0; $i -lt $names.Count; $i++) {
        $label = $names[$i]; $entry = $data[$i]
        if ($entry.Label -cne $label) { throw '指针备份的名称不匹配。' }
        $key = $cursors; $name = $label
        if ($label -eq 'Schemes:PawSprint') { $key = $schemes; $name = $scheme }
        if ($ownedOnly) {
            # A user may have saved a copy of our scheme and activated it.
            if ($anotherSavedScheme -and $label -ne 'Schemes:PawSprint') { continue }
            if ($label -eq '' -or $label -eq 'Scheme Source') {
                if (!$wasActive) { continue }
            } else {
                $now = [string]$key.GetValue($name, '')
                if (!$now.StartsWith("$base\set-", [StringComparison]::OrdinalIgnoreCase)) { continue }
            }
        }
        switch ($entry.Kind) {
            'Missing'      { $key.DeleteValue($name, $false) }
            'DWord'        { $key.SetValue($name, [int]$entry.Value, [Microsoft.Win32.RegistryValueKind]::DWord) }
            'String'       { $key.SetValue($name, [string]$entry.Value, [Microsoft.Win32.RegistryValueKind]::String) }
            'ExpandString' { $key.SetValue($name, [string]$entry.Value, [Microsoft.Win32.RegistryValueKind]::ExpandString) }
            default { throw '指针备份类型无效。' }
        }
    }
}
function Test-PawSprintReference([string]$folder) {
    # Save As records a list of paths. It does not copy the cursor files.
    $prefix = $folder + '\'
    foreach ($key in @($cursors, $schemes)) {
        foreach ($name in $key.GetValueNames()) {
            $raw = $key.GetValue($name, '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            if ($raw -isnot [string]) { continue }
            foreach ($value in @($raw, [Environment]::ExpandEnvironmentVariables($raw))) {
                if ($value.Replace('/', '\').IndexOf($prefix, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                    return $true
                }
            }
        }
    }
    return $false
}
function Remove-PawSprintFiles([string]$keep) {
    foreach ($dir in [IO.Directory]::GetDirectories($base, 'set-*')) {
        if ($dir -eq $keep -or (Split-Path $dir -Leaf) -notmatch '^set-[a-f0-9]{32}$') { continue }
        if ([IO.File]::GetAttributes($dir) -band [IO.FileAttributes]::ReparsePoint) { continue }
        try {
            if (Test-PawSprintReference $dir) {
                Write-Host "现有指针或已保存的方案仍在引用以下文件夹，已保留 $dir"
                continue
            }
            foreach ($role in $roles.Values) { [IO.File]::Delete((Join-Path $dir "$role.ani")) }
            [IO.Directory]::Delete($dir, $false)
        } catch { Write-Warning "指针方案已切换。无法安全清理目录 $dir，已停止清理该目录。" }
    }
}

$cursors = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Control Panel\Cursors')
$schemes = $cursors.CreateSubKey('Schemes')
try {
    $prior = @(Read-PawSprintState)
    if ([IO.File]::Exists($store)) {
        $original = ConvertFrom-Json -InputObject ([IO.File]::ReadAllText($store))
    } else {
        $original = $prior
    }
    if ($Action -eq 'Install') {
        $source = Join-Path $PSScriptRoot ([string]$Size)
        $setPath = Join-Path $base ('set-' + [Guid]::NewGuid().ToString('N'))
        $null = [IO.Directory]::CreateDirectory($setPath)
        $paths = @()
        foreach ($role in $roles.Values) {
            $dest = Join-Path $setPath "$role.ani"
            [IO.File]::Copy((Join-Path $source "$role.ani"), $dest, $false)
            $cursor = [PawSprintNative]::LoadCursorFromFile($dest)
            if ($cursor -eq [IntPtr]::Zero) { throw "Windows 无法载入 $role.ani，原方案未改动。" }
            $null = [PawSprintNative]::DestroyCursor($cursor)
            $paths += $dest
        }
        if (![IO.File]::Exists($store)) {
            $temp = Join-Path $base ([IO.Path]::GetRandomFileName())
            [IO.File]::WriteAllText($temp, (ConvertTo-Json -InputObject $prior -Depth 4))
            [IO.File]::Move($temp, $store)
        }
    }
    try {
        if ($Action -eq 'Install') {
            $schemes.SetValue($scheme, ($paths -join ','), [Microsoft.Win32.RegistryValueKind]::String)
            foreach ($label in $roles.Keys) {
                $path = Join-Path $setPath ($roles[$label] + '.ani')
                $cursors.SetValue($label, $path, [Microsoft.Win32.RegistryValueKind]::ExpandString)
            }
            $cursors.SetValue('', $scheme, [Microsoft.Win32.RegistryValueKind]::String)
            $cursors.SetValue('Scheme Source', 1, [Microsoft.Win32.RegistryValueKind]::DWord)
        } else {
            Restore-PawSprintState $original $true
        }
        Refresh-PawSprint
    } catch {
        Restore-PawSprintState $prior $false
        Refresh-PawSprint
        throw
    }
    if ($Action -eq 'Install') {
        Remove-PawSprintFiles $setPath
        Write-Host "双猫开跑！已应用 PawSprint，素材尺寸 $Size px。"
    } else {
        [IO.File]::Delete($store)
        Remove-PawSprintFiles ''
        Write-Host 'PawSprint 已卸载。仍在使用的素材会保留。'
    }
} finally {
    $schemes.Dispose()
    $cursors.Dispose()
}

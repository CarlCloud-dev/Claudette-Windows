[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $WindowsExecutable,
    [Parameter(Mandatory)] [string] $LinuxX64Helper,
    [Parameter(Mandatory)] [ValidatePattern('^[a-zA-Z0-9][a-zA-Z0-9_.@-]*$')] [string] $SshDestination,
    [ValidatePattern('^/[a-zA-Z0-9_./-]+$')] [string] $RemoteClaude = '/usr/local/bin/claude'
)

$ErrorActionPreference = 'Stop'
$app = Join-Path $env:LOCALAPPDATA 'Programs\Claudette-Windows'
$settings = Join-Path $env:LOCALAPPDATA 'Claudette-Windows'
$bin = Join-Path $env:LOCALAPPDATA 'bin'
$launcher = Join-Path $bin 'clw.cmd'
$shortcut = '@"%LOCALAPPDATA%\Programs\Claudette-Windows\claudette.exe" %*'
$command = Get-Command clw -ErrorAction SilentlyContinue
if ($command -and $command.Source -ne $launcher) {
    throw "clw is already provided by $($command.Source)"
}
if ((Test-Path -LiteralPath $launcher) -and ((Get-Content -LiteralPath $launcher -Raw -Encoding utf8).Trim() -ne $shortcut)) {
    throw "The existing $launcher belongs to a different installation."
}
$windows = (Get-Item -LiteralPath $WindowsExecutable).FullName
$linux = (Get-Item -LiteralPath $LinuxX64Helper).FullName
if ((Get-Item -LiteralPath $windows).Length -lt 1MB -or (Get-Item -LiteralPath $linux).Length -lt 1MB) {
    throw 'The Windows executable or Linux helper is incomplete.'
}
New-Item -Path $app, $settings, $bin -ItemType Directory -Force | Out-Null
Copy-Item -LiteralPath $windows -Destination (Join-Path $app 'claudette.exe')
Copy-Item -LiteralPath $linux -Destination (Join-Path $app 'claudette-linux-x64')
Set-Content -LiteralPath $launcher -Value $shortcut -Encoding utf8
$config = Join-Path $settings 'config.toml'
if (-not (Test-Path -LiteralPath $config)) {
    @(
        "host = `"$SshDestination`""
        "remote_claude = `"$RemoteClaude`""
        'forward_claude_env = false'
        'detach_timeout = "10m"'
    ) | Set-Content -LiteralPath $config -Encoding utf8
}
[pscustomobject]@{
    Binary = Join-Path $app 'claudette.exe'
    Launcher = $launcher
    Configuration = $config
}

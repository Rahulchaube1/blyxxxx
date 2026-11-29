[CmdletBinding()]
param([switch] $RunNow)

$ErrorActionPreference = 'Stop'
$taskName = 'Blyx GitHub Traffic'
$description = 'Blyx GitHub Traffic | Refresh the public repository traffic data hourly using the signed-in account.'
$root = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Blyx\GitHubTraffic'
$appRoot = Join-Path $root 'app'
$state = Join-Path $root 'state'
$files = @('collect.py', 'dashboard.py', 'discover.py', 'github_api.py', 'refresh.py')

$command = (Get-Command python.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$python = (& $command -c 'import sys; assert sys.version_info >= (3,10); print(sys.executable)').Trim()
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $python -PathType Leaf)) {
    throw 'Install Python 3.10 or later for this account before registering the refresh.'
}
$windowless = Join-Path (Split-Path -Parent $python) 'pythonw.exe'
if (Test-Path -LiteralPath $windowless -PathType Leaf) { $python = $windowless }
$git = (Get-Command git.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$account = [Security.Principal.WindowsIdentity]::GetCurrent().Name

foreach ($directory in @($root, $appRoot, $state)) {
    if ((Test-Path -LiteralPath $directory) -and ((Get-Item -LiteralPath $directory -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected directory link at $directory"
    }
}
$existing = Get-ScheduledTask -TaskName $taskName -TaskPath '\' -ErrorAction SilentlyContinue
if ($existing -and ($existing.Description -ne $description -or -not $existing.Actions[0].Arguments.Contains($appRoot))) {
    throw 'A different scheduled task already uses this name.'
}
$hashes = foreach ($file in $files) { (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot $file) -Algorithm SHA256).Hash }
$hash = [Security.Cryptography.SHA256]::Create()
try {
    $digest = [BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::ASCII.GetBytes(($hashes -join '')))).Replace('-', '').ToLowerInvariant()
} finally { $hash.Dispose() }
$app = Join-Path $appRoot $digest
[IO.Directory]::CreateDirectory($app) | Out-Null
if ((Get-Item -LiteralPath $app -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'The installed tool directory is a link.' }
for ($i = 0; $i -lt $files.Length; $i++) {
    $from = Join-Path $PSScriptRoot $files[$i]
    $to = Join-Path $app $files[$i]
    if (-not (Test-Path -LiteralPath $to)) {
        $staged = Join-Path $app ([IO.Path]::GetRandomFileName())
        try {
            [IO.File]::Copy($from, $staged, $false)
            if ((Get-FileHash -LiteralPath $staged -Algorithm SHA256).Hash -ne $hashes[$i]) { throw "Source changed while copying $($files[$i])." }
            [IO.File]::Move($staged, $to)
        } finally { if ([IO.File]::Exists($staged)) { [IO.File]::Delete($staged) } }
    }
    if (((Get-Item -LiteralPath $to -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        (Get-FileHash -LiteralPath $to -Algorithm SHA256).Hash -ne $hashes[$i]) { throw "Unexpected installed bytes for $($files[$i])." }
}
$script = Join-Path $app 'refresh.py'
$action = New-ScheduledTaskAction -Execute $python -Argument ('-B "{0}" --git "{1}" --state-dir "{2}"' -f $script, $git, $state) -WorkingDirectory $app
$trigger = New-ScheduledTaskTrigger -Once -At (Get-Date).AddHours(1) -RepetitionInterval (New-TimeSpan -Hours 1)
$principal = New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive -RunLevel Limited
$settings = New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 55) -RestartCount 2 -RestartInterval (New-TimeSpan -Minutes 5)
$definition = New-ScheduledTask -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Description $description
Register-ScheduledTask -TaskName $taskName -TaskPath '\' -InputObject $definition -Force | Out-Null
if ($RunNow) { Start-ScheduledTask -TaskName $taskName -TaskPath '\' }
Get-ScheduledTaskInfo -TaskName $taskName -TaskPath '\' | Select-Object TaskName, LastRunTime, LastTaskResult, NextRunTime

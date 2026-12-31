$ErrorActionPreference = 'Stop'
$setup = Join-Path $PSScriptRoot 'MessageSaverBot-Setup.exe'
$dest = Join-Path $env:RUNNER_TEMP 'MessageSaverV2'
function Install-MessageSaver {
    $process = Start-Process -FilePath $setup -ArgumentList "/S /D=$dest" -PassThru
    if (!$process.WaitForExit(90000)) {
        $process.Kill()
        throw 'Setup timed out'
    }
    if ($process.ExitCode -ne 0) { throw "Setup failed ($($process.ExitCode))" }
    foreach ($file in @('discord_client.exe', '.env', 'config.toml', 'Uninstall.exe', 'README.md')) {
        if (!(Test-Path -LiteralPath (Join-Path $dest $file))) { throw "Missing $file" }
    }
}
Install-MessageSaver
if (!(Select-String -Path (Join-Path $dest 'config.toml') -Pattern '^archive_all_servers = false$')) {
    throw 'Automatic archiving must be off on a fresh install'
}
if (!(Select-String -Path (Join-Path $dest 'config.toml') -Pattern '^save_dms = false$')) {
    throw 'DM saving must default to off'
}
if (!(Select-String -Path (Join-Path $dest 'config.toml') -Pattern '^auto-update = "Off"$')) {
    throw 'Auto-update must be off on a fresh install'
}
if (!(Select-String -Path (Join-Path $dest 'config.toml') -Pattern '^Enforce-Public-dashboard = "On"$')) {
    throw 'Public dashboard must default to On on a fresh install'
}
$installed = Join-Path $dest 'discord_client.exe'
$built = Join-Path $PSScriptRoot '..\Discord-Bot\target\release\discord_client.exe'
if ((Get-FileHash $installed).Hash -ne (Get-FileHash $built).Hash) {
    throw 'Installed bot differs from the release build'
}
if ((& $installed --version) -ne '2.4.1') { throw 'Unexpected version' }
# Start with the blank template. The bot must stop before any login attempt.
$errLog = Join-Path $env:RUNNER_TEMP 'startup.log'
$choice = Join-Path $env:RUNNER_TEMP 'menu.txt'
Set-Content -Path $choice -Value '2' -Encoding ascii
$app = Start-Process -FilePath $installed -WorkingDirectory $dest -NoNewWindow -PassThru -RedirectStandardInput $choice -RedirectStandardError $errLog
if (!$app.WaitForExit(15000)) { $app.Kill(); throw 'Blank credentials did not stop startup' }
if ($app.ExitCode -eq 0 -or !(Select-String -Pattern 'distinct official bot tokens|DISCORD_BOT_TOKENS' -Path $errLog)) {
    throw 'Expected a prompt for bot credentials'
}
$secrets = Join-Path $dest '.env'
$config = Join-Path $dest 'config.toml'
# Option 4 must reach the terminal token check even when all other tokens are blank.
Set-Content -Path $choice -Value '4' -Encoding ascii
$app = Start-Process -FilePath $installed -WorkingDirectory $dest -NoNewWindow -PassThru -RedirectStandardInput $choice -RedirectStandardError $errLog
if (!$app.WaitForExit(15000)) { $app.Kill(); throw 'Viewer startup timed out' }
if ($app.ExitCode -eq 0 -or !(Select-String -Pattern 'Register a terminal token' -Path $errLog)) {
    throw 'Viewer did not reach terminal authentication'
}
if (Test-Path (Join-Path $dest 'data')) { throw 'Viewer created a database folder' }
Set-Content $secrets '# preserve test'
Set-Content $config 'port = 8790'
Install-MessageSaver
if ((Get-Content $secrets) -ne '# preserve test' -or (Get-Content $config) -ne 'port = 8790') {
    throw 'Reinstallation overwrote local settings'
}
Write-Host 'PASS fresh install, executable hash, blank credential check, offline viewer and reinstall'

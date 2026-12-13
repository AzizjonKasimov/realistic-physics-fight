<#
.SYNOPSIS
Puts the Fight page's relay Worker on Cloudflare, or checks the one there.

.DESCRIPTION
Deploys worker.js as the Worker fight-relay (wrangler.toml), gives it the
relay's key as two secrets, TURN_KEY_ID and TURN_KEY_API_TOKEN, then checks it
as -Check does. Its keys come from Bitwarden through bwenv (.bwenv beside this
script names the item realistic_physics_fight: CLOUDFLARE_ACCOUNT_ID and
CLOUDFLARE_API_TOKEN for wrangler, and the relay's two); run without them, it
starts itself again through bwenv. No key is printed or written to a file:
wrangler reads its token from the environment, and the two secrets reach it
together on its standard input.

-Check needs no keys: it asks the Worker for passwords as the game's page does
(the address in web/relay.js), prints only the relay's addresses and how long
the passwords last, and makes sure a page of another site is refused.

.EXAMPLE
.\relay\deploy.ps1
Deploys the Worker, sets its secrets, and checks it.

.EXAMPLE
.\relay\deploy.ps1 -Check
Checks the Worker that is on Cloudflare now.
#>
param([switch]$Check)

$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$site = "https://azizjonkasimov.github.io"

# The address the game's pages ask (web/relay.js), so the check asks the same.
function Get-PasswordsUrl {
    $relayJs = [IO.File]::ReadAllText((Join-Path $here "..\web\relay.js"))
    if ($relayJs -notmatch 'const PASSWORDS_URL = "([^"]+)"') { throw "web/relay.js has no PASSWORDS_URL line." }
    return $Matches[1]
}

function Test-Relay([string]$Url) {
    $answer = Invoke-RestMethod -Uri $Url -Headers @{ Origin = $site } -TimeoutSec 20
    $urls = @($answer.iceServers | ForEach-Object { $_.urls } | ForEach-Object { $_ })
    $relays = @($urls | Where-Object { $_ -match '^turns?:' })
    if ($relays.Count -eq 0) { throw "The Worker answered without relay addresses." }
    Write-Host ("The Worker gave the game's site {0} relay addresses, with passwords for {1} h:" -f $relays.Count, [math]::Round($answer.ttl / 3600))
    $urls | ForEach-Object { Write-Host "  $_" }
    try {
        Invoke-WebRequest -Uri $Url -Headers @{ Origin = "https://example.com" } -TimeoutSec 20 | Out-Null
        throw "The Worker answered a page of another site; it should refuse it."
    }
    catch [Microsoft.PowerShell.Commands.HttpResponseException] {
        if ([int]$_.Exception.Response.StatusCode -ne 403) { throw }
        Write-Host "A page of another site is refused (403)."
    }
}

if ($Check) {
    Test-Relay (Get-PasswordsUrl)
    exit 0
}

if (-not $env:BWENV_ACTIVE) {
    # bwenv reads .bwenv in the folder it starts in.
    Push-Location $here
    try { & bwenv pwsh -NoProfile -File (Join-Path $here "deploy.ps1") }
    finally { Pop-Location }
    exit $LASTEXITCODE
}

foreach ($name in "CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN", "TURN_KEY_ID", "TURN_KEY_API_TOKEN") {
    if (-not [Environment]::GetEnvironmentVariable($name)) { throw "bwenv gave no ${name}: check the item realistic_physics_fight in Bitwarden." }
}
$env:WRANGLER_SEND_METRICS = "false"
$config = Join-Path $here "wrangler.toml"
$npx = (Get-Command npx.cmd -ErrorAction Stop).Source

# Runs wrangler with its arguments; a secret, when given, goes to its standard
# input with no line break after it, so it is never on a command line.
function Invoke-Wrangler([string[]]$Arguments, [string]$Secret) {
    $info = [Diagnostics.ProcessStartInfo]::new($npx)
    foreach ($argument in @("--yes", "wrangler@4") + $Arguments + @("--config", $config)) { $info.ArgumentList.Add($argument) }
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $process = [Diagnostics.Process]::Start($info)
    if ($Secret) { $process.StandardInput.Write($Secret) }
    $process.StandardInput.Close()
    $output = $process.StandardOutput.ReadToEnd()
    $process.WaitForExit()
    Write-Host $output
    if ($process.ExitCode -ne 0) { throw "wrangler $($Arguments -join ' ') failed (exit $($process.ExitCode))." }
    return $output
}

$deployed = Invoke-Wrangler @("deploy")
# Both secrets in one new version of the Worker: set one at a time, the
# version between them paired the new key's ID with the old key's secret,
# and Cloudflare refused it (HTTP 401) for a moment (2026-12-13).
$secrets = @{ TURN_KEY_ID = $env:TURN_KEY_ID; TURN_KEY_API_TOKEN = $env:TURN_KEY_API_TOKEN } | ConvertTo-Json -Compress
Invoke-Wrangler @("secret", "bulk") $secrets | Out-Null

$url = Get-PasswordsUrl
if ($deployed -match '(https://fight-relay\.[a-z0-9-]+\.workers\.dev)') {
    $live = "$($Matches[1])/"
    if ($live -ne $url) {
        Write-Host "The Worker is at $live, but web/relay.js asks ${url}: set PASSWORDS_URL there to it, then run .\relay\deploy.ps1 -Check."
        exit 1
    }
}
# A new version takes a few seconds to reach every Cloudflare city.
for ($try = 1; ; $try++) {
    try { Test-Relay $url; break }
    catch {
        if ($try -ge 5) { throw }
        Write-Host "Not yet ($($_.Exception.Message.Trim())); asking again in 5 s."
        Start-Sleep -Seconds 5
    }
}

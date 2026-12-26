<#
.SYNOPSIS
Plays the phone controller page (web/pad.html) with real touches in Safari on
iPhone simulators, on GitHub's Macs, and says whether any touch zooms it,
leaves a button pressed, or never does what it is for (a tap on Join joins).

.DESCRIPTION
Only iOS itself shows whether an iPhone zooms the page: Safari ignores the
page's "do not zoom", and a desktop browser at an iPhone's size never zooms.
So this starts .github/workflows/iphone-check.yml, which plays the page of
-Ref ("now") beside the one of -Base ("before") on the iOS versions that
GitHub's Macs have (tools/iphone/play.py says which touches), waits for it,
and prints the touches that zoomed a page, left a button pressed, or never did
what they are for. An hour once GitHub's Macs are free; when none is, it asks
for them again. Costs nothing, since the repository is public.

-Ref must be pushed. Only starts a run on GitHub and downloads what came of it
into -Out: the whole tables, and a picture of each zoomed page. Needs gh,
signed in. Ends with 1 when the page of -Ref zoomed, a button of it stayed
pressed, a touch never did what it is for, or a run did not finish.

A simulator's Safari is the phone's own Safari, but its touches come from a
script: a real iPhone in real hands is still the last word.

.PARAMETER Ref
The branch whose page to check: the one checked out here, unless given.

.PARAMETER Base
The commit whose page to play beside it; none plays only the page of -Ref, in
half the time.

.PARAMETER Joins
Only tap the join screen fast at random, on so many fresh pages each way the
phone is held, and play the controller on a slow phone: to look for a zoom that
comes once in many tries.

.PARAMETER Out
Where the tables and pictures go, a folder a run.

.EXAMPLE
.\tools\iphone_check.ps1

.EXAMPLE
.\tools\iphone_check.ps1 -Base none -Joins 100
#>
param(
    [string]$Ref = "",
    [string]$Base = "origin/main",
    [int]$Joins = 0,
    [string]$Out = "output\iphone_check"
)

$ErrorActionPreference = "Stop"
$repo = "AzizjonKasimov/realistic-physics-fight"
$workflow = "iphone-check.yml"
$root = Split-Path -Parent $PSScriptRoot
if (-not $Ref) {
    $Ref = (& git -C $root rev-parse --abbrev-ref HEAD).Trim()
}
if (-not (& git -C $root ls-remote --heads origin $Ref)) {
    throw "The branch $Ref is not on GitHub: push it first."
}

$asked = (Get-Date).ToUniversalTime().AddSeconds(-5)
& gh workflow run $workflow --repo $repo --ref $Ref -f "base=$Base" -f "joins=$Joins" | Out-Host
if ($LASTEXITCODE -ne 0) {
    throw "GitHub did not take the check. It starts it only once $workflow is on main."
}
$run = $null
for ($try = 0; $try -lt 30 -and -not $run; $try++) {
    Start-Sleep -Seconds 2
    $run = & gh run list --repo $repo --workflow $workflow --branch $Ref --event workflow_dispatch --limit 5 --json databaseId,createdAt,url |
        ConvertFrom-Json | Where-Object { ([datetime]$_.createdAt).ToUniversalTime() -ge $asked } |
        Sort-Object createdAt | Select-Object -Last 1
}
if (-not $run) {
    throw "The check started, but GitHub does not list it: look at https://github.com/$repo/actions."
}
Write-Host "==> $($run.url)"

# GitHub gives a job up after a quarter of an hour without a free Mac.
for ($again = 0; ; $again++) {
    do {
        Start-Sleep -Seconds 20
        $state = & gh run view $run.databaseId --repo $repo --json status,conclusion,jobs | ConvertFrom-Json
    } until ($state.status -eq "completed")
    $without = @($state.jobs | Where-Object { $_.conclusion -eq "cancelled" })
    if (-not $without -or $again -ge 8) {
        break
    }
    Write-Host "    no Mac was free for $(($without | ForEach-Object { $_.name }) -join ' and '): asking again"
    & gh run rerun $run.databaseId --repo $repo --failed | Out-Null
    Start-Sleep -Seconds 60
}

$folder = Join-Path $root (Join-Path $Out $run.databaseId)
New-Item -ItemType Directory -Force $folder | Out-Null
& gh run download $run.databaseId --repo $repo --dir $folder | Out-Host

foreach ($job in $state.jobs) {
    Write-Host "==> $($job.name): $($job.conclusion)"
    $name = $job.name -replace '^iOS ([\d.]+), .*, (.+)$', 'iOS-$1-$2'
    $file = Join-Path $folder "$name\result.json"
    if (-not (Test-Path -LiteralPath $file)) {
        Write-Host "    It left no result."
        continue
    }
    $rows = @(Get-Content -Raw -LiteralPath $file | ConvertFrom-Json)
    foreach ($page in $rows | Group-Object page) {
        $zoomed = @($page.Group | Where-Object { [math]::Abs($_.most - 1) -gt 0.005 })
        Write-Host "    $($page.Name): zoomed by $($zoomed.Count) of $($page.Count) ways to touch it"
        foreach ($row in $zoomed) {
            Write-Host "        $($row.held), $($row.case): $($row.most) times its size, then $($row.ends)"
        }
        foreach ($row in $page.Group | Where-Object { $_.stuck }) {
            Write-Host "        $($row.held), $($row.case): $($row.stuck -join ' and ') stayed pressed"
        }
        foreach ($case in $page.Group | Group-Object held, case) {
            if (-not ($case.Group | Where-Object { -not $_.problem })) {
                Write-Host "        $($case.Group[0].held), $($case.Group[0].case): never did what it is for: $($case.Group[-1].problem)"
            }
        }
        foreach ($row in $page.Group | Where-Object { $_.taps -and $_.presses -ne $_.taps }) {
            Write-Host "        $($row.held), $($row.case): $($row.presses) of $($row.taps) quick taps pressed"
        }
    }
}
Write-Host "The whole tables and the pictures: $folder"
if ($state.conclusion -ne "success") {
    exit 1
}

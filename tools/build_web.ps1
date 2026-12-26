<#
.SYNOPSIS
Builds the browser version of the game into target\web.

.DESCRIPTION
Builds the game for WebAssembly and lays out the Fight page beside it: the
page with the game's version, the engine's, and what is new in this version
filled in (from Cargo.toml, the engine Cargo pins, and CHANGELOG.md), the
wasm, the two scripts that ship in crates, miniquad's loader (gl.js, with
the slash and quote keys' codes corrected) and the engine's patched quad-snd
audio plugin (audio.js), and the page's own
dualsense.js, which drives a DualSense directly for its rumble, and for phones
as controllers phones.js, PeerJS (peerjs.min.js), relay.js, qrcode.js, and the
phones' own page, pad.html. The engine's site
serves this folder as its /fight/ page, beside the sandbox; the page reaches
the site's own visit counting, app manifest, and icons one folder up.

.EXAMPLE
.\tools\build_web.ps1 -Serve
Builds it and serves it at http://localhost:8081/ (the parts one folder up are
missing there; the engine's site build brings them).

.EXAMPLE
.\tools\build_web.ps1 -PageOnly
Writes only the page and its own scripts into the last build's target\web, in
seconds, keeping that build's wasm, gl.js, and audio.js: for work on the page
alone, which a full build makes wait minutes.
#>
param(
    [switch]$Serve,
    [int]$Port = 8081,
    [switch]$PageOnly
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$wasmTarget = "wasm32-unknown-unknown"
$siteDir = Join-Path $repoRoot "target/web"

function Get-Cargo {
    $fromPath = Get-Command cargo -ErrorAction SilentlyContinue
    if ($fromPath) { return $fromPath.Source }
    $candidate = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
    if (Test-Path $candidate) { return $candidate }
    throw "Could not find cargo. Install Rust with: winget install Rustlang.Rustup; then restart PowerShell."
}

# v0.1 for 0.1.0 and v0.1.2 for 0.1.2, as the game and the engine write it.
function Get-Label([string]$Version) {
    $parts = $Version.Split(".")
    if ($parts.Count -eq 3 -and $parts[2] -eq "0") {
        return "v$($parts[0]).$($parts[1])"
    }
    return "v$Version"
}

# The changes listed under the newest entry of CHANGELOG.md, which must be the
# entry for this version.
function Get-NewestChanges([string]$Label) {
    $lines = [IO.File]::ReadAllLines((Join-Path $repoRoot "CHANGELOG.md"))
    $first = 0
    while ($first -lt $lines.Count -and -not $lines[$first].StartsWith("## ")) { $first++ }
    $heading = if ($first -lt $lines.Count) { $lines[$first] } else { "" }
    if ($heading -notmatch "^## $([regex]::Escape($Label)) \(\d{4}-\d{2}-\d{2}\)\s*$") {
        throw "CHANGELOG.md should start with an entry for $Label, headed '## $Label (YYYY-MM-DD)', not '$heading'. Bump Cargo.toml and CHANGELOG.md together."
    }
    $changes = @()
    for ($i = $first + 1; $i -lt $lines.Count -and -not $lines[$i].StartsWith("## "); $i++) {
        if ($lines[$i].StartsWith("- ")) { $changes += $lines[$i].Substring(2).Trim() }
    }
    if ($changes.Count -eq 0) { throw "CHANGELOG.md's entry for $Label lists no changes ('- ' lines)." }
    return $changes
}

# miniquad's gl.js (MIT or Apache-2.0, https://github.com/not-fl3/miniquad)
# turns each key's browser code into a number that miniquad's Rust side turns
# back into a key (src/native/wasm/keycodes.rs). It sends the slash key as 189
# and the quote key as 222, numbers the Rust side does not know. The Rust
# side, and gl.js's own key handler, which stops Firefox's Quick Find on these
# two keys, both expect 47 and 39: sent the others, Firefox opens its search
# bar in the middle of a fight, and the keys go there. So the copy the page
# loads gets 47 and 39, with a line saying so at its top. Then every number
# the copy sends must be one the Rust side knows. miniquad 0.4.11, the newest
# in December 2026, still sends 189 and 222; the build stops if a version no
# longer has these lines, or sends any key its Rust side does not know, to
# check its key codes and update or drop this fix. The engine's
# tools/build_web.ps1 does the same for the sandbox.
function Repair-MiniquadKeys([string]$Path, [string]$Crate, [string]$Version) {
    $fixes = @(
        @{ From = 'case "Slash": return 189;'; To = 'case "Slash": return 47;' },
        @{ From = 'case "Quote": return 222;'; To = 'case "Quote": return 39;' }
    )
    $text = [IO.File]::ReadAllText($Path)
    foreach ($fix in $fixes) {
        $count = ([regex]::Matches($text, [regex]::Escape($fix.From))).Count
        if ($count -ne 1) {
            throw "miniquad $Version's gl.js should contain '$($fix.From)' exactly once, found $count. Check its key codes against its src/native/wasm/keycodes.rs, then update or drop Repair-MiniquadKeys in tools/build_web.ps1."
        }
        $text = $text.Replace($fix.From, $fix.To)
    }
    $table = [regex]::Match($text, '(?s)function into_sapp_keycode\(.*?\n}').Value
    $sent = @([regex]::Matches($table, 'case "(\w+)": return (\d+);'))
    $known = @{}
    foreach ($arm in [regex]::Matches([IO.File]::ReadAllText((Join-Path $Crate "src/native/wasm/keycodes.rs")), '(\d+) => KeyCode::')) {
        $known[[int]$arm.Groups[1].Value] = $true
    }
    if ($sent.Count -lt 100 -or $known.Count -lt 100) {
        throw "Could not read miniquad $Version's key tables (gl.js's into_sapp_keycode gave $($sent.Count) keys, src/native/wasm/keycodes.rs $($known.Count)). Check them by hand, then update Repair-MiniquadKeys in tools/build_web.ps1."
    }
    $unknown = @($sent | Where-Object { -not $known.ContainsKey([int]$_.Groups[2].Value) } | ForEach-Object { "$($_.Groups[1].Value) as $($_.Groups[2].Value)" })
    if ($unknown.Count -gt 0) {
        throw "miniquad $Version's gl.js sends keys its Rust side does not know: $($unknown -join ', '). Add each to Repair-MiniquadKeys in tools/build_web.ps1 with the number src/native/wasm/keycodes.rs gives it."
    }
    $note = "// miniquad $Version's gl.js, with the slash and quote keys sent as 47 and 39 instead of 189 and 222 (tools/build_web.ps1).`n"
    [IO.File]::WriteAllText($Path, $note + $text, [Text.UTF8Encoding]::new($false))
}

$cargo = Get-Cargo
Push-Location $repoRoot
try {
    $json = & $cargo metadata --format-version 1 --filter-platform $wasmTarget
    if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed with exit code $LASTEXITCODE" }
    $metadata = ($json -join "`n") | ConvertFrom-Json
    $package = { param($name) $metadata.packages | Where-Object { $_.name -eq $name } | Select-Object -First 1 }
    $game = & $package "realistic_physics_fight"
    $engine = & $package "realistic_physics"
    $label = Get-Label $game.version
    $engineLabel = Get-Label $engine.version
    $changes = Get-NewestChanges $label

    if (-not $PageOnly) {
        Write-Host "==> Build the game for the web (wasm32, Release)"
        & $cargo build --release --target $wasmTarget --bin realistic_physics_fight
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    }
} finally {
    Pop-Location
}

if ($PageOnly) {
    # The last build's wasm and crates' scripts stay; only the page and its
    # own files below are written again.
    foreach ($name in @("realistic_physics_fight.wasm", "gl.js", "audio.js")) {
        if (-not (Test-Path -LiteralPath (Join-Path $siteDir $name))) {
            throw "-PageOnly needs an earlier full build in $siteDir; $name is missing."
        }
    }
} else {
    $wasm = Join-Path $repoRoot "target/$wasmTarget/release/realistic_physics_fight.wasm"
    if (Test-Path -LiteralPath $siteDir) { Remove-Item -LiteralPath $siteDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $siteDir | Out-Null
    Copy-Item -LiteralPath $wasm -Destination $siteDir
    # The page's loader has to match the miniquad the game was built with (with
    # two key codes corrected, Repair-MiniquadKeys), and the sound plugin is the
    # engine's patched quad-snd's.
    foreach ($script in @(@{ Package = "miniquad"; File = "js/gl.js" }, @{ Package = "quad-snd"; File = "js/audio.js" })) {
        $crate = & $package $script.Package
        $path = Join-Path (Split-Path -Parent $crate.manifest_path) $script.File
        if (-not (Test-Path -LiteralPath $path)) { throw "$($script.Package) $($crate.version) does not ship $($script.File)." }
        Copy-Item -LiteralPath $path -Destination $siteDir
        if ($script.Package -eq "miniquad") {
            Repair-MiniquadKeys (Join-Path $siteDir "gl.js") (Split-Path -Parent $crate.manifest_path) $crate.version
        }
    }
}
# The license of MuJoCo, from whose source the engine's code that moves the
# fighters' skeletons is rebuilt: it asks to go wherever that code goes, the
# built game included. The page's About part links to it.
$license = Join-Path (Split-Path -Parent $engine.manifest_path) "LICENSES/MuJoCo-Apache-2.0.txt"
Copy-Item -LiteralPath $license -Destination $siteDir
# The page's own script that drives a DualSense directly, for its rumble.
Copy-Item -LiteralPath (Join-Path $repoRoot "web/dualsense.js") -Destination $siteDir
# Phones as controllers: the page's side (phones.js), PeerJS, which connects
# the phones, relay.js, which gets the relay for links that cannot go
# straight, and qrcode.js, which draws the code they scan (PeerJS and
# qrcode.js are MIT, in LICENSES/); pad.html, the phones' own page, is
# written below.
foreach ($script in @("phones.js", "peerjs.min.js", "relay.js", "qrcode.js")) {
    Copy-Item -LiteralPath (Join-Path $repoRoot "web/$script") -Destination $siteDir
}

# A returning visitor's browser may hold the last build's files for a while,
# so each URL carries its content's hash and every build loads its own.
function Get-Stamp([string]$Name) {
    return (Get-FileHash -LiteralPath (Join-Path $siteDir $Name) -Algorithm SHA256).Hash.Substring(0, 12).ToLowerInvariant()
}
$page = [IO.File]::ReadAllText((Join-Path $repoRoot "web/index.html"))
$news = ($changes | ForEach-Object { "<li>$([Net.WebUtility]::HtmlEncode($_))</li>" }) -join ""
$replacements = @(
    @{ From = '<span class="version"></span>'; To = "<span class=`"version`">$label</span>"; Count = 2 },
    @{ From = '<span class="engine-version"></span>'; To = "<span class=`"engine-version`">$engineLabel</span>"; Count = 1 },
    @{ From = '<ul class="news"></ul>'; To = "<ul class=`"news`">$news</ul>"; Count = 1 },
    @{ From = 'src="gl.js"'; To = "src=`"gl.js?v=$(Get-Stamp 'gl.js')`""; Count = 1 },
    @{ From = 'src="audio.js"'; To = "src=`"audio.js?v=$(Get-Stamp 'audio.js')`""; Count = 1 },
    @{ From = 'src="dualsense.js"'; To = "src=`"dualsense.js?v=$(Get-Stamp 'dualsense.js')`""; Count = 1 },
    @{ From = 'src="peerjs.min.js"'; To = "src=`"peerjs.min.js?v=$(Get-Stamp 'peerjs.min.js')`""; Count = 1 },
    @{ From = 'src="relay.js"'; To = "src=`"relay.js?v=$(Get-Stamp 'relay.js')`""; Count = 1 },
    @{ From = 'src="qrcode.js"'; To = "src=`"qrcode.js?v=$(Get-Stamp 'qrcode.js')`""; Count = 1 },
    @{ From = 'src="phones.js"'; To = "src=`"phones.js?v=$(Get-Stamp 'phones.js')`""; Count = 1 },
    @{ From = 'load("realistic_physics_fight.wasm")'; To = "load(`"realistic_physics_fight.wasm?v=$(Get-Stamp 'realistic_physics_fight.wasm')`")"; Count = 1 }
)
foreach ($replacement in $replacements) {
    $found = ([regex]::Matches($page, [regex]::Escape($replacement.From))).Count
    if ($found -ne $replacement.Count) {
        throw "web/index.html should contain $($replacement.From) $($replacement.Count) time(s), found $found."
    }
    $page = $page.Replace($replacement.From, $replacement.To)
}
[IO.File]::WriteAllText((Join-Path $siteDir "index.html"), $page, [Text.UTF8Encoding]::new($false))

# The phones' own page loads its scripts by their content's hash too.
$padPage = [IO.File]::ReadAllText((Join-Path $repoRoot "web/pad.html"))
foreach ($padScript in @("peerjs.min.js", "relay.js")) {
    $padFrom = "src=`"$padScript`""
    $found = ([regex]::Matches($padPage, [regex]::Escape($padFrom))).Count
    if ($found -ne 1) { throw "web/pad.html should contain $padFrom once, found $found." }
    $padPage = $padPage.Replace($padFrom, "src=`"$($padScript)?v=$(Get-Stamp $padScript)`"")
}
[IO.File]::WriteAllText((Join-Path $siteDir "pad.html"), $padPage, [Text.UTF8Encoding]::new($false))

$wasmKb = (Get-Item -LiteralPath (Join-Path $siteDir "realistic_physics_fight.wasm")).Length / 1KB
Write-Host ""
Write-Host ("Built the Fight page {0} on engine {1} in {2} (wasm {3:N0} KB)" -f $label, $engineLabel, $siteDir, $wasmKb)

if ($Serve) {
    & (Join-Path $PSScriptRoot "serve_web.ps1") -Port $Port -Root $siteDir
}

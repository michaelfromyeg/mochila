# Smoke test of the mochila CLI on native Windows: the golden corpus is Unix-only, so this
# checks that paths, homes and placements work with drive-letter paths. CI runs it on
# windows-latest after `cargo xtask check`.
#
# Usage: pwsh packaging/windows/smoke.ps1 [path\to\mochila.exe]
param([string]$Mochila = "target\debug\mochila.exe")
$ErrorActionPreference = "Stop"

function Invoke-Mochila {
    & $Mochila @args
    if ($LASTEXITCODE -ne 0) { throw "mochila $args exited with $LASTEXITCODE" }
}

function Assert-File([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "expected a file at $Path" }
}

function Assert-Missing([string]$Path) {
    if (Test-Path -LiteralPath $Path) { throw "expected nothing at $Path" }
}

$Mochila = (Resolve-Path $Mochila).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ("mochila-smoke-" + [guid]::NewGuid())
$home_ = Join-Path $root "home"
New-Item -ItemType Directory -Force -Path $home_ | Out-Null
$env:HOME = $home_
$env:USERPROFILE = $home_

try {
    Invoke-Mochila validate fixtures\sample-plugin

    $out = Join-Path $root "out"
    Invoke-Mochila build fixtures\sample-plugin --out $out --no-harness-check
    Assert-File (Join-Path $out "claude\plugins\sample-plugin\.claude-plugin\plugin.json")
    Assert-File (Join-Path $out "antigravity\plugins\sample-plugin\.antigravity-plugin\plugin.json")

    # User-scope apply writes under the (temporary) profile, including Claude Desktop's
    # Windows config, and unapply removes it again.
    Invoke-Mochila apply fixtures\sample-plugin --target "claude,codex,claude-desktop"
    Assert-File (Join-Path $home_ ".agents\skills\code-review\SKILL.md")
    Assert-File (Join-Path $home_ "AppData\Roaming\Claude\claude_desktop_config.json")
    $applied = Get-Content (Join-Path $home_ ".mochila\applied.json") -Raw
    if ($applied -match '\\\\') { throw "applied.json records backslash paths: $applied" }
    Invoke-Mochila unapply com.acme/sample-plugin
    Assert-Missing (Join-Path $home_ ".agents\skills\code-review\SKILL.md")

    # Project-scope apply into a project on the same drive, with relative paths.
    $project = Join-Path $root "project"
    New-Item -ItemType Directory -Force -Path $project | Out-Null
    Copy-Item -Recurse fixtures\sample-plugin (Join-Path $project "plugin")
    Push-Location $project
    try {
        Invoke-Mochila apply plugin --scope project --target "claude,codex"
        Assert-File (Join-Path $project ".mcp.json")
        Assert-File (Join-Path $project ".agents\skills\code-review\SKILL.md")
    } finally {
        Pop-Location
    }

    # Install places files for harnesses that load a plugin directory, and uninstall
    # removes them.
    Invoke-Mochila install fixtures\sample-plugin --scope user --all --target "cursor,antigravity"
    Assert-File (Join-Path $home_ ".cursor\plugins\local\sample-plugin\.cursor-plugin\plugin.json")
    Assert-File (Join-Path $home_ ".gemini\config\plugins\sample-plugin\.antigravity-plugin\plugin.json")
    Invoke-Mochila uninstall --scope user
    Assert-Missing (Join-Path $home_ ".cursor\plugins\local\sample-plugin")

    # A harness CLI installed by npm is a .cmd shim. mochila has to find `codex.cmd` by
    # name to detect it (codex --version) and to run its plugin commands.
    $bin = Join-Path $root "bin"
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    $log = Join-Path $root "codex.log"
    Set-Content -Path (Join-Path $bin "codex.cmd") -Encoding ascii -Value @(
        "@echo off",
        "if ""%1""==""--version"" (echo codex-cli 0.175.0 & exit /b 0)",
        "echo %* >> ""$log"""
    )
    $env:PATH = "$bin;$env:PATH"
    Invoke-Mochila install fixtures\sample-plugin --scope user --target codex
    $calls = Get-Content $log -Raw
    if ($calls -notmatch "plugin marketplace add" -or $calls -notmatch "plugin add sample-plugin@mochila-sample-plugin") {
        throw "mochila didn't drive codex.cmd as expected: $calls"
    }
    Invoke-Mochila uninstall --scope user
    if ((Get-Content $log -Raw) -notmatch "plugin remove sample-plugin@mochila-sample-plugin") {
        throw "mochila didn't uninstall through codex.cmd"
    }

    # The completion script loads in PowerShell and offers mochila's commands.
    Invoke-Mochila completions powershell | Out-String | Invoke-Expression
    foreach ($line in "mochila una", "moch una") {
        $offered = (TabExpansion2 $line $line.Length).CompletionMatches.CompletionText
        if ($offered -notcontains "unapply") { throw "completing '$line' offered: $offered" }
    }

    Write-Output "windows smoke test passed"
} finally {
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}

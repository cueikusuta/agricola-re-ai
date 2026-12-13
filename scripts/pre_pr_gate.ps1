<#
.SYNOPSIS
    Run the required local pre-PR gates for a card or module target.
.DESCRIPTION
    Executes in order and exits non-zero on the first failure:
      1. cargo fmt --all -- --check
      2. cargo clippy --locked --all-targets --all-features -- -D warnings
      3. cargo test --locked --test <arg> (if tests/<arg>.rs exists)
         or cargo test --locked --lib <arg>
      4. python3 scripts/validate_bga_card_specs.py
      5. python3 scripts/card_verification_blockers.py
      6. python3 scripts/validate_card_catalog.py
.EXAMPLE
    .\scripts\pre_pr_gate.ps1 a006_storage_barn
#>
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Target
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Target)) {
    [Console]::Error.WriteLine("Usage: .\scripts\pre_pr_gate.ps1 <test_target_or_lib_filter>")
    exit 2
}

function Resolve-Python {
    foreach ($candidate in @("python3", "python")) {
        $cmd = Get-Command $candidate -ErrorAction SilentlyContinue
        if ($null -ne $cmd) {
            try {
                & $candidate -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)" 2>$null
                if ($LASTEXITCODE -eq 0) {
                    return @($candidate)
                }
            } catch {
                # Ignore Windows Store App Execution Alias stubs and try next candidate.
            }
        }
    }
    $pyCmd = Get-Command "py" -ErrorAction SilentlyContinue
    if ($null -ne $pyCmd) {
        try {
            & py -3 -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)" 2>$null
            if ($LASTEXITCODE -eq 0) {
                return @("py", "-3")
            }
        } catch {
        }
    }
    [Console]::Error.WriteLine("Error: Python 3.10+ interpreter (python3 / python / py -3) not found.")
    exit 1
}

$pythonCmd = @(Resolve-Python)
$pythonExe = $pythonCmd[0]
$pythonPrefix = @($pythonCmd | Select-Object -Skip 1)
& $pythonExe @pythonPrefix (Join-Path $PSScriptRoot "pre_pr_gate.py") $Target
exit $LASTEXITCODE

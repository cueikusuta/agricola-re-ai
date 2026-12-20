# Optional Python checks only. Verify Rust on GitHub Actions after push.
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Target
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Target)) {
    [Console]::Error.WriteLine("Usage: .\scripts\pre_pr_gate.ps1 <card_or_module>")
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

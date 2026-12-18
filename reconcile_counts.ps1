# Reconcile C++ test counts vs Rust test counts per source file.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$cppDir = Join-Path $root "aria2-src\test"
$rustDir = Join-Path $root "aria2-rs\tests"

# C++ counts (strict: registered CPPUNIT_TEST at line start)
$cppCounts = @{}
Get-ChildItem $cppDir\*.cc | ForEach-Object {
    $c = (Select-String -Path $_.FullName -Pattern '^\s*CPPUNIT_TEST\(' | Measure-Object).Count
    $cppCounts[$_.Name] = $c
}

# Rust files: parse referenced C++ file names from comments
$rustByCpp = @{}   # cpp name -> list of "rustfile(count)"
Get-ChildItem $rustDir\*.rs | ForEach-Object {
    $content = Get-Content $_.FullName -Raw
    $testCount = ([regex]::Matches($content, '#\[test\]')).Count
    # find all *Test.cc / *Test1.cc style names mentioned
    $refs = [regex]::Matches($content, '([A-Za-z0-9_]+\.cc)\b') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
    if ($refs.Count -eq 0) { $refs = @("(none)") }
    foreach ($r in $refs) {
        if (-not $rustByCpp.ContainsKey($r)) { $rustByCpp[$r] = @() }
        $rustByCpp[$r] += "$($_.Name)($testCount)"
    }
}

Write-Host "=== C++ files with NO Rust reference ==="
foreach ($k in ($cppCounts.Keys | Sort-Object)) {
    if (-not $rustByCpp.ContainsKey($k)) {
        Write-Host ("{0} : cpp={1}" -f $k, $cppCounts[$k])
    }
}

Write-Host ""
Write-Host "=== Count mismatches (Rust tests referencing a C++ file vs C++ count) ==="
foreach ($k in ($cppCounts.Keys | Sort-Object)) {
    if ($rustByCpp.ContainsKey($k)) {
        # sum counts only if exactly one rust file references it; skip multi-ref (ambiguous)
        $entries = $rustByCpp[$k]
        if ($entries.Count -eq 1) {
            if ($entries[0] -match '\((\d+)\)') {
                $rc = [int]$matches[1]
                if ($rc -ne $cppCounts[$k]) {
                    Write-Host ("{0} : cpp={1} rust={2}  [{3}]" -f $k, $cppCounts[$k], $rc, $entries[0])
                }
            }
        } else {
            Write-Host ("{0} : cpp={1} MULTI-REF [{2}]" -f $k, $cppCounts[$k], ($entries -join ", "))
        }
    }
}

Write-Host ""
Write-Host "=== Rust files referencing C++ names not in cpp test dir ==="
foreach ($k in ($rustByCpp.Keys | Sort-Object)) {
    if (-not $cppCounts.ContainsKey($k) -and $k -ne "(none)") {
        Write-Host ("{0} -> [{1}]" -f $k, ($rustByCpp[$k] -join ", "))
    }
}
# Precise reconciliation: map each Rust test file to its C++ source via header comment.
$root = Split-Path $PSScriptRoot -Parent
$cppDir = Join-Path $root "aria2-src\test"
$rustDir = Join-Path $root "aria2-rs\tests"

$cppCounts = @{}
Get-ChildItem $cppDir\*.cc | ForEach-Object {
    $c = (Select-String -Path $_.FullName -Pattern '^\s*CPPUNIT_TEST\(' | Measure-Object).Count
    $cppCounts[$_.Name] = $c
}

$rustFiles = Get-ChildItem $rustDir\*.rs
$mapping = @{}   # cpp name -> rust file info
$unmapped = @()

foreach ($rf in $rustFiles) {
    $head = (Get-Content $rf.FullName -TotalCount 8) -join "`n"
    $testCount = (Select-String -Path $rf.FullName -Pattern '^\s*#\[test\]' | Measure-Object).Count
    # look for a C++ test file name in the header
    $m = [regex]::Matches($head, '([A-Za-z0-9_]+\.cc)')
    $cppName = $null
    foreach ($mm in $m) {
        $n = $mm.Groups[1].Value
        if ($cppCounts.ContainsKey($n)) { $cppName = $n; break }
    }
    if ($cppName) {
        if ($mapping.ContainsKey($cppName)) {
            Write-Host ("DUPLICATE-MAP: {0} mapped to both {1} and {2}" -f $cppName, $mapping[$cppName].File, $rf.Name)
        }
        $mapping[$cppName] = @{ File = $rf.Name; Count = $testCount }
    } else {
        $unmapped += "{0} ({1} tests)" -f $rf.Name, $testCount
    }
}

Write-Host ""
Write-Host "=== MISMATCHES (cpp registered vs rust count) ==="
$mismatchTotal = 0
foreach ($k in ($cppCounts.Keys | Sort-Object)) {
    $cppN = $cppCounts[$k]
    if ($cppN -eq 0) { continue }
    if ($mapping.ContainsKey($k)) {
        $rN = $mapping[$k].Count
        if ($rN -ne $cppN) {
            $delta = $rN - $cppN
            $mismatchTotal += $delta
            Write-Host ("{0}: cpp={1} rust={2} delta={3:+0;-0}  [{4}]" -f $k, $cppN, $rN, $delta, $mapping[$k].File)
        }
    } else {
        Write-Host ("{0}: cpp={1} rust=MISSING" -f $k, $cppN)
        $mismatchTotal += -$cppN
    }
}

Write-Host ""
Write-Host ("Net delta (rust - cpp) over mapped+missing: {0}" -f $mismatchTotal)
$totalRust = 0
foreach ($rf in $rustFiles) { $totalRust += (Select-String -Path $rf.FullName -Pattern '^\s*#\[test\]' | Measure-Object).Count }
$totalCpp = ($cppCounts.Values | Measure-Object -Sum).Sum
Write-Host ("TOTAL rust tests: {0} / cpp registered: {1} / delta: {2:+0;-0}" -f $totalRust, $totalCpp, ($totalRust - $totalCpp))

Write-Host ""
Write-Host "=== Rust files with no C++ mapping in header ==="
$unmapped | ForEach-Object { Write-Host $_ }
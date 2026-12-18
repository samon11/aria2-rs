# Test Migration Tracker
# This script counts migrated tests vs total C++ tests

$cppTestDir = "../aria2-src/test"
$rustTestDir = "tests"

Write-Host "=== aria2 C++ to Rust Migration Progress ===" -ForegroundColor Cyan
Write-Host ""

# Count C++ test files
$cppTestFiles = Get-ChildItem "$cppTestDir\*.cc" | Where-Object { $_.Name -like "*Test.cc" }
Write-Host "C++ Test Files: $($cppTestFiles.Count)" -ForegroundColor Yellow

# Count C++ test methods
$totalCppTests = 0
foreach ($file in $cppTestFiles) {
    $content = Get-Content $file.FullName -Raw
    $matches = [regex]::Matches($content, 'void\s+test\w+\s*\(')
    $totalCppTests += $matches.Count
}
Write-Host "C++ Test Methods: $totalCppTests" -ForegroundColor Yellow
Write-Host ""

# Count Rust test files
if (Test-Path $rustTestDir) {
    $rustTestFiles = Get-ChildItem "$rustTestDir\*.rs" -ErrorAction SilentlyContinue
    Write-Host "Rust Test Files: $($rustTestFiles.Count)" -ForegroundColor Green
} else {
    Write-Host "Rust Test Files: 0" -ForegroundColor Red
}

# Count Rust test methods
$totalRustTests = 0
if (Test-Path $rustTestDir) {
    foreach ($file in $rustTestFiles) {
        $content = Get-Content $file.FullName -Raw
        $matches = [regex]::Matches($content, '#\[test\]')
        $totalRustTests += $matches.Count
    }
}
Write-Host "Rust Test Methods: $totalRustTests" -ForegroundColor Green
Write-Host ""

# Calculate progress
if ($totalCppTests -gt 0) {
    $progress = [math]::Round(($totalRustTests / $totalCppTests) * 100, 2)
    Write-Host "Migration Progress: $progress%" -ForegroundColor $(if ($progress -ge 80) { "Green" } elseif ($progress -ge 50) { "Yellow" } else { "Red" })
}

Write-Host ""
Write-Host "=== Running Rust Tests ===" -ForegroundColor Cyan

# Run cargo test and capture output
$env:PATH = [Environment]::GetEnvironmentVariable("PATH", "User") + ";" + [Environment]::GetEnvironmentVariable("PATH", "Machine")
$testOutput = cargo test --manifest-path aria2-rs/Cargo.toml 2>&1 | Out-String

# Extract test results
if ($testOutput -match 'test result: ok\. (\d+) passed') {
    Write-Host "Tests Passed: $($matches[0])" -ForegroundColor Green
}
if ($testOutput -match '(\d+) failed') {
    Write-Host "Tests Failed: $($matches[0])" -ForegroundColor Red
}

Write-Host ""
Write-Host "=== Migration Complete ===" -ForegroundColor Cyan
# Installs the latest RobstuRust release for the current user and starts it.
#   powershell -c "irm https://github.com/FreezyleAlva/RobstuRust/releases/latest/download/install.ps1 | iex"
# No administrator rights, no Node.js and no Rust are needed.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $base = 'https://github.com/FreezyleAlva/RobstuRust/releases/latest/download'
    $name = 'RobstuRust-windows-x64.zip'
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'RobstuRust needs 64-bit Windows 10 or 11.' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $temp = Join-Path ([IO.Path]::GetTempPath()) ('RobstuRust-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        Write-Host 'Downloading RobstuRust...'
        $zip = Join-Path $temp $name
        $sums = Join-Path $temp 'SHA256SUMS'
        Invoke-WebRequest "$base/$name" -OutFile $zip -UseBasicParsing
        Invoke-WebRequest "$base/SHA256SUMS" -OutFile $sums -UseBasicParsing
        $line = Get-Content $sums | Where-Object { $_.EndsWith("  $name") } | Select-Object -First 1
        if (-not $line) { throw 'The checksum list does not contain the download.' }
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $line.Split(' ')[0]) { throw 'The download is damaged. Please try again.' }
        Expand-Archive $zip (Join-Path $temp 'app')
        & (Join-Path $temp 'app\robsturust.exe') start
        if ($LASTEXITCODE) { throw 'RobstuRust could not start.' }
        Write-Host 'Done. Look for the orange gear next to the clock, or behind the ^ arrow.' -ForegroundColor Green
    }
    finally {
        Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

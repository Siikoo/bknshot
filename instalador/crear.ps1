# Compila bknshot y crea en dist\ el instalador y la versión portátil. Necesita Inno Setup 6:
#   winget install JRSoftware.InnoSetup
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot

# Los mensajes internos de error incluyen rutas del equipo que compila: se quita la carpeta
# personal para que no aparezca el nombre de usuario. Sustituye a los rustflags de .cargo.
$flags = '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$root=bknshot"
$previous = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
Push-Location $root
try {
    cargo build --release --locked -p bknshot --target-dir target/dist
    if ($LASTEXITCODE) { throw 'No se pudo compilar.' }
    $version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
        Where-Object name -eq 'bknshot' | ForEach-Object version

    $iscc = "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles |
        ForEach-Object { "$_\Inno Setup 6\ISCC.exe" } | Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (!$iscc) { throw 'Falta Inno Setup 6: winget install JRSoftware.InnoSetup' }
    & $iscc /Qp "/DVersion=$version" "/DExe=$root\target\dist\release\bknshot.exe" "$PSScriptRoot\bknshot.iss"
    if ($LASTEXITCODE) { throw 'No se pudo crear el instalador.' }
    Copy-Item target/dist/release/bknshot.exe "dist/bknshot-$version-portable.exe"
    Get-ChildItem dist | Select-Object Name, Length
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
}

param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][ValidateSet('x64','arm64')][string]$Architecture
)
$ErrorActionPreference = 'Stop'
function Invoke-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}
$work = Join-Path $env:RUNNER_TEMP ('folderoo-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $work
$payload = New-Item -ItemType Directory -Path (Join-Path $work 'payload')
$source = (Resolve-Path "target/release/hash-folderoo.exe").Path
$dest = (Resolve-Path './dist').Path
Copy-Item -LiteralPath $source -Destination $payload.FullName
Copy-Item -LiteralPath 'license.md' -Destination $payload.FullName
$notices = (Resolve-Path 'third-party-notices.txt').Path
Copy-Item -LiteralPath $notices -Destination $payload.FullName
$noticeHash = (Get-FileHash -LiteralPath $notices -Algorithm SHA256).Hash
$sha = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
$base = "hash-folderoo-$Version-windows-$Architecture"
$msi = Join-Path $dest "$base.msi"
$setup = Join-Path $dest "$base-setup.exe"
Invoke-Checked dotnet @('tool','install','--tool-path',(Join-Path $work 'wix'),'wix','--version','6.0.2')
$wix = Join-Path $work 'wix/wix.exe'
Invoke-Checked $wix @('build','-arch',$Architecture,'-d',"Version=$Version",'-d',"Payload=$($payload.FullName)",'-out',$msi,'packaging/native/windows.wxs')
$nsis = Get-Command makensis.exe -ErrorAction SilentlyContinue
if (-not $nsis) {
    $nsisPath = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'
    if (-not (Test-Path -LiteralPath $nsisPath)) { throw 'NSIS is not present on this image.' }
} else { $nsisPath = $nsis.Source }
Invoke-Checked $nsisPath @("/DOUTPUT=$setup", "/DVERSION=$Version", "/DPAYLOAD=$($payload.FullName)", 'packaging/native/windows.nsi')
if ((Get-Item -LiteralPath $setup).VersionInfo.ProductVersion -ne $Version) { throw 'Setup version metadata mismatch' }
$admin = Join-Path $work 'msi-unpack'
$extract = Start-Process msiexec.exe -ArgumentList @('/a', ('"' + $msi + '"'), '/qn', ('TARGETDIR="' + $admin + '"')) -PassThru -Wait
if ($extract.ExitCode -ne 0) { throw "MSI administrative extraction failed ($($extract.ExitCode))" }
$msiExe = @(Get-ChildItem -LiteralPath $admin -Recurse -Filter hash-folderoo.exe -File)
if ($msiExe.Count -ne 1 -or (Get-FileHash -LiteralPath $msiExe[0].FullName).Hash -ne $sha) { throw 'MSI payload mismatch' }
$msiNotice = @(Get-ChildItem -LiteralPath $admin -Recurse -Filter third-party-notices.txt -File)
if ($msiNotice.Count -ne 1 -or (Get-FileHash -LiteralPath $msiNotice[0].FullName).Hash -ne $noticeHash) { throw 'MSI notice mismatch' }
$fromSetup = Join-Path $work 'setup-install'
$install = Start-Process -FilePath $setup -Wait -PassThru -ArgumentList ('/S /D=' + $fromSetup)
if ($install.ExitCode -ne 0) { throw "Setup failed ($($install.ExitCode))" }
$actual = Join-Path $fromSetup 'hash-folderoo.exe'
if ((Get-FileHash -LiteralPath $actual).Hash -ne $sha) { throw 'Setup payload mismatch' }
$setupNotice = Join-Path $fromSetup 'third-party-notices.txt'
if ((Get-FileHash -LiteralPath $setupNotice).Hash -ne $noticeHash) { throw 'Setup notice mismatch' }
Invoke-Checked $actual @('--version')
$foreign = Join-Path $fromSetup 'unrelated-test.txt'
Set-Content -LiteralPath $foreign 'keep'
$uninstall = Start-Process -FilePath (Join-Path $fromSetup 'Uninstall.exe') -Wait -PassThru -ArgumentList ('/S _?=' + $fromSetup)
if ($uninstall.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $foreign) -or (Test-Path -LiteralPath $actual) -or (Test-Path -LiteralPath $setupNotice)) {
    throw 'Setup uninstall failed ownership smoke test'
}

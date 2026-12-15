# TamgaPort sous Windows, pour de vrai : un programme est installé comme d'habitude (Program Files,
# registre, menu Démarrer), TAMGA capture son installation et le range sur une « clé » ; il est
# désinstallé, puis lancé deux fois depuis la clé : ses réglages doivent rester sur la clé et le PC
# doit retrouver son état d'avant (y compris ses propres réglages sous le même nom).
# Puis une vraie installation (Notepad++, sans fenêtre) est capturée.
$ErrorActionPreference = "Stop"
$T = (Resolve-Path "core\target\release\tamga-cli.exe").Path
$cle = Join-Path $env:RUNNER_TEMP "cle"
New-Item -ItemType Directory -Force $cle | Out-Null
function Check($ok, $what) { if ($ok) { Write-Host "OK : $what" } else { Write-Host "ÉCHEC : $what"; $script:fail = 1 } }
$fail = 0
function Reg-Exists($k) { & reg.exe query $k *> $null; return $LASTEXITCODE -eq 0 }
function Reg-Dword($k, $v) { $o = & reg.exe query $k /v $v 2>$null; foreach ($l in $o) { if ($l -match "$v\s+REG_DWORD\s+0x([0-9a-fA-F]+)") { return [Convert]::ToInt32($Matches[1], 16) } }; return $null }
function Reg16($p) { [System.Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($p)) }

# ------------------------------------------------------------------ installation du compteur, capturée
& $T port start; if ($LASTEXITCODE) { throw "tamga port start" }
$dir = "C:\Program Files\Compteur TAMGA"
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item tests\tamgaport\compteur\target\release\compteur.exe $dir
& reg.exe add "HKLM\SOFTWARE\TamgaTest Compteur" /v InstallDir /d "$dir" /f | Out-Null
& reg.exe add "HKCU\Software\TamgaTest Compteur" /v Chemin /d "$dir\compteur.exe" /f | Out-Null
$u = "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\CompteurTAMGA"
& reg.exe add $u /v DisplayName /d "Compteur TAMGA" /f | Out-Null
& reg.exe add $u /v DisplayVersion /d "1.0" /f | Out-Null
& reg.exe add $u /v Publisher /d "TAMGA Test" /f | Out-Null
& reg.exe add $u /v InstallLocation /d "$dir" /f | Out-Null
& reg.exe add $u /v DisplayIcon /d "$dir\compteur.exe" /f | Out-Null
$menu = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Compteur TAMGA"
New-Item -ItemType Directory -Force $menu | Out-Null
$s = (New-Object -ComObject WScript.Shell).CreateShortcut("$menu\Compteur TAMGA.lnk"); $s.TargetPath = "$dir\compteur.exe"; $s.Save()
& $T port finish --out $cle; if ($LASTEXITCODE) { throw "tamga port finish" }

$app = Join-Path $cle "TamgaPort\Compteur TAMGA"
Check (Test-Path "$cle\TamgaPort.exe") "menu TamgaPort.exe sur la clé"
Check (Test-Path "$app\App\compteur.exe") "programme copié dans App"
Get-Content "$app\tamgaport.json"
$j = Get-Content "$app\tamgaport.json" | ConvertFrom-Json
Check ($j.exe -eq "compteur.exe") "programme principal : compteur.exe"
Check ($j.registry -contains "HKCU\Software\TamgaTest Compteur") "clé HKCU capturée"
Check ($j.registry -contains "HKLM\SOFTWARE\TamgaTest Compteur") "clé HKLM capturée"
$r = Reg16 "$app\Data\registre.reg"; $r
Check ($r.Contains('%TAMGAPORT_APP%\\compteur.exe')) "dossier d'installation remplacé par la marque dans le registre"
Check (Test-Path "$app\Data\registre-machine.reg") "registre de l'ordinateur (HKLM) gardé à part"
(Get-Item "$cle\TamgaPort.exe").VersionInfo | Format-List FileDescription, ProductName, ProductVersion

# ------------------------------------------------------------------ désinstallé : comme un autre PC
Remove-Item -Recurse -Force $dir, $menu
& reg.exe delete "HKLM\SOFTWARE\TamgaTest Compteur" /f | Out-Null
& reg.exe delete "HKCU\Software\TamgaTest Compteur" /f | Out-Null
& reg.exe delete $u /f | Out-Null

# ------------------------------------------------------------------ 1er lancement depuis la clé
$p = Start-Process -FilePath "$cle\TamgaPort.exe" -ArgumentList '"Compteur TAMGA"' -Wait -PassThru
Check ($p.ExitCode -eq 0) "1er lancement (code $($p.ExitCode))"
Check (-not (Test-Path "$env:APPDATA\TamgaTest Compteur")) "PC propre : rien dans APPDATA"
Check (-not (Reg-Exists "HKCU\Software\TamgaTest Compteur")) "PC propre : rien dans le registre"
Check ((Get-Content "$app\Data\APPDATA\TamgaTest Compteur\compte.txt") -eq "1") "compte = 1, sur la clé"
$r = Reg16 "$app\Data\registre.reg"
Check ($r.Contains('"Compte"=dword:00000001')) "registre de la clé : Compte = 1"
Check ($r.Contains('%TAMGAPORT_APP%\\compteur.exe')) "registre de la clé : marque gardée"

# ------------------------------------------------------------------ 2e lancement, le PC a ses propres réglages
& reg.exe add "HKCU\Software\TamgaTest Compteur" /v Compte /t REG_DWORD /d 99 /f | Out-Null
$p = Start-Process -FilePath "$cle\TamgaPort.exe" -ArgumentList '"Compteur TAMGA"' -Wait -PassThru
Check ($p.ExitCode -eq 0) "2e lancement (code $($p.ExitCode))"
Check ((Get-Content "$app\Data\APPDATA\TamgaTest Compteur\compte.txt") -eq "2") "compte = 2, sur la clé (pas 100)"
Check ((Reg-Dword "HKCU\Software\TamgaTest Compteur" "Compte") -eq 99) "réglage du PC rendu : Compte = 99"
Check (-not (Test-Path "$env:TEMP\TamgaPort\Compteur TAMGA")) "pas de reste dans %TEMP%"

# ------------------------------------------------------------------ vraie installation : Notepad++
# (7-Zip est déjà installé sur les machines de GitHub : rien de nouveau n'apparaîtrait.)
if (Test-Path "C:\Program Files\Notepad++") { Write-Host "Notepad++ déjà installé ici : essai sauté" } else {
  Invoke-WebRequest -Uri "https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.7.1/npp.8.7.1.Installer.x64.exe" -OutFile "$env:RUNNER_TEMP\npp.exe"
  & $T port start; if ($LASTEXITCODE) { throw "tamga port start (Notepad++)" }
  Start-Process -FilePath "$env:RUNNER_TEMP\npp.exe" -ArgumentList "/S" -Wait
  & $T port finish --out $cle; if ($LASTEXITCODE) { throw "tamga port finish (Notepad++)" }
  $z = Get-ChildItem "$cle\TamgaPort" -Directory | Where-Object { $_.Name -like "Notepad++*" } | Select-Object -First 1
  Check ($null -ne $z) "Notepad++ rangé sur la clé"
  if ($z) {
    Get-Content "$($z.FullName)\tamgaport.json"
    Check (Test-Path "$($z.FullName)\App\notepad++.exe") "Notepad++ : notepad++.exe dans App"
    Check ((Get-Content "$($z.FullName)\tamgaport.json" | ConvertFrom-Json).exe -eq "notepad++.exe") "Notepad++ : programme principal notepad++.exe"
  }
}
# ------------------------------------------------------------------ le menu de la clé (capture d'écran)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$m = Start-Process -FilePath "$cle\TamgaPort.exe" -PassThru
Start-Sleep 4
$bnd = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $bnd.Width, $bnd.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bnd.Location, [System.Drawing.Point]::Empty, $bnd.Size)
$codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$ep = New-Object System.Drawing.Imaging.EncoderParameters 1
$ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 70L
$bmp.Save("$env:RUNNER_TEMP\menu.jpg", $codec, $ep)
$g.Dispose(); $bmp.Dispose()
Check (-not $m.HasExited) "menu ouvert (programme toujours en cours)"
Stop-Process -Id $m.Id -Force -ErrorAction SilentlyContinue
Write-Host "CAPTURE-BASE64-DEBUT"; [Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:RUNNER_TEMP\menu.jpg")); Write-Host "CAPTURE-BASE64-FIN"

& $T port list $cle
if ($fail) { throw "TamgaPort : des vérifications ont échoué" }

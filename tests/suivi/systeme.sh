#!/usr/bin/env bash
# Dans la machine virtuelle : « Mises à jour par le système » pour de vrai.
#  1. Dépôt local : bat 0.24.0 (.deb publié sur GitHub) est installé par TAMGA (converti si besoin), puis
#     suivi par le lien de la 0.25.0 et confié au système. Le service tamga-depot range la 0.25.0
#     (vérifiée, convertie) dans le dépôt local ; le gestionnaire de paquets du système la voit et
#     l'installe, comme n'importe quelle mise à jour.
#  2. Dépôt de l'éditeur : sur Fedora et openSUSE, le dépôt RPM de Google Chrome ; sur Debian, le dépôt APT
#     de VS Code. TAMGA l'ajoute au système avec la clé ; le gestionnaire de paquets l'accepte ; puis il
#     est repris et tout disparaît.
#  3. Reprendre bat : le service, son utilisateur, le dépôt local et sa déclaration disparaissent ; bat
#     reste installé ; le gestionnaire de paquets marche toujours.
# Inside the virtual machine: a followed program handed over to the system's own update manager.

set -u
OUT=~/t/sortie
RES=$OUT/resultat.md
mkdir -p "$OUT"
. /etc/os-release
T=~/t/tamga-cli
chmod +x "$T"
fail=0
echo "### $PRETTY_NAME — mises à jour par le système" > "$RES"
note() { echo "$*"; echo "- $*" >> "$RES"; }

run() {
  local label=$1 f=$2
  shift 2
  if "$@" > "$OUT/$f.txt" 2>&1; then
    note "OK : $label"
  else
    note "ÉCHEC : $label (voir $f.txt)"
    fail=1
  fi
  tail -n 25 "$OUT/$f.txt"
}

check() {
  local label=$1
  shift
  if "$@" >> "$OUT/verifications.txt" 2>&1; then note "OK : $label"; else note "ÉCHEC : $label"; fail=1; fi
}

case "$ID" in
  fedora) M=dnf ;;
  opensuse*) M=zypper ;;
  arch) M=pacman ;;
  *) M=apt ;;
esac

# Fichier qui déclare le dépôt local au gestionnaire de paquets.
declared() {
  case $M in
    dnf) test -f /etc/yum.repos.d/tamga.repo ;;
    zypper) test -f /etc/zypp/repos.d/tamga.repo ;;
    pacman) grep -qxF '[tamga]' /etc/pacman.conf ;;
    apt) test -f /etc/apt/sources.list.d/tamga.sources ;;
  esac
}

B=https://github.com/sharkdp/bat/releases/download
OLD=$B/v0.24.0/bat_0.24.0_amd64.deb
NEW=$B/v0.25.0/bat_0.25.0_amd64.deb

# ------------------------------------------------------------------ 1. dépôt local
run "bat 0.24.0 installé par TAMGA" bat-ancien "$T" suivre ajouter "$OLD" --nom bat --oui
check "bat 0.24.0 en place" sh -c 'bat --version | grep -F "bat 0.24.0"'
"$T" suivre retirer bat > /dev/null 2>&1
run "bat suivi par le lien de la 0.25.0 (pas encore installée)" bat-suivi "$T" suivre ajouter "$NEW" --nom bat
run "bat confié au système (dépôt local de TAMGA)" bat-systeme "$T" suivre systeme bat
check "minuteur tamga-depot actif" systemctl is-active --quiet tamga-depot.timer
check "service tamga-depot sans erreur" sh -c '! systemctl is-failed --quiet tamga-depot.service'
check "service sous l'utilisateur tamga-depot (sans droits)" sh -c 'getent passwd tamga-depot && systemctl show -p User --value tamga-depot.service | grep -qx tamga-depot'
check "dépôt local déclaré à $M" declared
check "bat 0.25.0 rangé dans le dépôt local" sh -c 'grep -F "\"version\": \"0.25.0" /var/lib/tamga/etat.json && ls /var/lib/tamga/depot | grep -F 0.25.0'
check "le dépôt appartient au service, pas à l'utilisateur" sh -c 'test "$(stat -c %U /var/lib/tamga/depot)" = tamga-depot'
sudo journalctl -u tamga-depot.service --no-pager > "$OUT/depot-journal.txt" 2>&1
cp /var/lib/tamga/etat.json "$OUT/" 2> /dev/null
ls -la /var/lib/tamga/depot > "$OUT/depot-contenu.txt" 2>&1
"$T" suivre liste > "$OUT/liste.txt" 2>&1
check "« tamga suivre liste » le dit" grep -F "dépôt local" "$OUT/liste.txt"
"$T" suivre systeme > "$OUT/statut.txt" 2>&1
check "« tamga suivre systeme » montre la version rangée" grep -F "0.25.0" "$OUT/statut.txt"
# Le logiciel n'est plus vérifié par l'utilisateur : c'est le système qui s'en occupe.
"$T" suivre verifier > "$OUT/verifier.txt" 2>&1
check "la vérification de l'utilisateur laisse bat au système" sh -c "! grep -q '^bat ' '$OUT/verifier.txt'"

# Le gestionnaire de paquets du système voit la mise à jour, puis l'installe.
case $M in
  dnf)
    check "dnf voit la mise à jour de bat" sh -c 'sudo dnf -q check-update --refresh --repo=tamga bat; [ $? = 100 ]'
    run "mise à jour par dnf" maj sudo dnf -y upgrade --repo=tamga bat ;;
  zypper)
    sudo zypper --non-interactive refresh tamga > "$OUT/zypper-refresh.txt" 2>&1
    check "zypper voit la mise à jour de bat" sh -c 'zypper --non-interactive list-updates -r tamga | grep -w bat'
    run "mise à jour par zypper" maj sudo zypper --non-interactive update -r tamga bat ;;
  pacman)
    sudo pacman -Sy > "$OUT/pacman-sy.txt" 2>&1
    check "pacman voit bat 0.25.0 dans [tamga]" sh -c 'pacman -Sl tamga | grep -F "bat 0.25.0"'
    run "mise à jour par pacman" maj sudo pacman -S --noconfirm tamga/bat ;;
  apt)
    sudo apt-get update > "$OUT/apt-update.txt" 2>&1
    check "apt voit bat 0.25.0 dans le dépôt local" sh -c 'apt-cache policy bat | grep -F "file:/var/lib/tamga/depot"'
    run "mise à jour par apt" maj sudo DEBIAN_FRONTEND=noninteractive apt-get install -y bat=0.25.0 ;;
esac
check "bat 0.25.0 installé par le gestionnaire de paquets du système" sh -c 'bat --version | grep -F "bat 0.25.0"'

# ------------------------------------------------------------------ 2. dépôt de l'éditeur
case $M in
  dnf | zypper)
    R=$(printf '[google-chrome]\nname=google-chrome\nbaseurl=https://dl.google.com/linux/chrome/rpm/stable/x86_64\nenabled=1\ngpgcheck=1\ngpgkey=https://dl.google.com/linux/linux_signing_key.pub\n')
    run "Chrome suivi (dépôt RPM de Google, clé importée)" chrome "$T" suivre ajouter "$R" --paquet google-chrome-stable --nom chrome
    run "Chrome confié au système (dépôt de l'éditeur)" chrome-systeme "$T" suivre systeme chrome
    check "fiche « dépôt de l'éditeur »" grep -F '"mode": "native"' /etc/tamga/suivi/chrome.json
    if [ $M = dnf ]; then
      F=/etc/yum.repos.d/tamga-chrome.repo
      check "dnf connaît google-chrome-stable par ce dépôt" sh -c 'sudo dnf -q repoquery --repo=tamga-chrome google-chrome-stable | grep -F google-chrome-stable'
    else
      F=/etc/zypp/repos.d/tamga-chrome.repo
      check "zypper connaît google-chrome-stable par ce dépôt" zypper --non-interactive search --repo tamga-chrome --match-exact google-chrome-stable
    fi
    check "dépôt de Google déclaré, paquets vérifiés avec la clé" sh -c "grep -F 'gpgcheck=1' $F && grep -F RPM-GPG-KEY-tamga-chrome-1 $F"
    cp "$F" "$OUT/" 2> /dev/null
    run "Chrome repris" chrome-reprendre "$T" suivre reprendre chrome
    check "dépôt de Google retiré" sh -c "test ! -e $F && test ! -e /etc/tamga/suivi/chrome.json && ! ls /etc/pki/rpm-gpg/ | grep -q tamga-chrome" ;;
  apt)
    run "VS Code suivi (dépôt APT de Microsoft, clé importée)" code "$T" suivre ajouter "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main" --paquet code --cle https://packages.microsoft.com/keys/microsoft.asc
    run "VS Code confié au système (dépôt de l'éditeur)" code-systeme "$T" suivre systeme code
    check "fiche « dépôt de l'éditeur »" grep -F '"mode": "native"' /etc/tamga/suivi/code.json
    check "dépôt de Microsoft déclaré avec sa clé" sh -c 'grep -F "Signed-By: /etc/apt/keyrings/tamga-code.gpg" /etc/apt/sources.list.d/tamga-code.sources && test -s /etc/apt/keyrings/tamga-code.gpg'
    check "apt connaît code par ce dépôt" sh -c 'apt-cache policy code | grep -F packages.microsoft.com/repos/code'
    cp /etc/apt/sources.list.d/tamga-code.sources "$OUT/" 2> /dev/null
    run "VS Code repris" code-reprendre "$T" suivre reprendre code
    check "dépôt de Microsoft retiré" sh -c 'test ! -e /etc/apt/sources.list.d/tamga-code.sources && test ! -e /etc/apt/keyrings/tamga-code.gpg' ;;
esac

# ------------------------------------------------------------------ 3. reprendre bat
run "bat repris par TAMGA" bat-reprendre "$T" suivre reprendre bat
check "service et minuteur retirés" sh -c 'test ! -e /etc/systemd/system/tamga-depot.service && test ! -e /etc/systemd/system/tamga-depot.timer'
check "dépôt local et utilisateur tamga-depot retirés" sh -c 'test ! -e /var/lib/tamga && ! getent passwd tamga-depot && test ! -e /etc/tamga'
if declared; then note "ÉCHEC : déclaration du dépôt local encore là"; fail=1; else note "OK : déclaration du dépôt local retirée"; fi
check "bat reste installé" sh -c 'bat --version | grep -F "bat 0.25.0"'
case $M in
  dnf) run "dnf marche toujours" dnf-apres sudo dnf -q makecache ;;
  zypper) run "zypper marche toujours" zypper-apres sudo zypper --non-interactive refresh ;;
  pacman) run "pacman marche toujours" pacman-apres sudo pacman -Sy ;;
  apt) run "apt marche toujours" apt-apres sudo apt-get update ;;
esac
if grep -qE "tamga|TAMGA" "$OUT/$M-apres.txt" 2> /dev/null; then note "ÉCHEC : le gestionnaire parle encore du dépôt de TAMGA"; fail=1; fi

# Diagnostic
if [ $fail = 1 ]; then
  echo "--- journal du service"
  tail -n 120 "$OUT/depot-journal.txt"
  cat "$OUT/etat.json" "$OUT/depot-contenu.txt" 2> /dev/null
  cat "$OUT/verifications.txt"
fi
{ echo; echo '```'; "$T" suivre liste 2>&1; echo '```'; } >> "$RES"
exit $fail

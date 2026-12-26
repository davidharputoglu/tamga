#!/usr/bin/env bash
# Dans la machine virtuelle : « Mises à jour par le système » pour de vrai.
#  1. Dépôt local : un petit logiciel d'essai (paquet .deb « tamga-essai », servi en HTTPS sur la machine)
#     est suivi et installé par TAMGA en version 1.0 (converti si besoin), puis confié au système. La 2.0
#     paraît : le service tamga-depot la range (convertie) dans le dépôt local ; le gestionnaire de paquets
#     du système la voit et l'installe, comme n'importe quelle mise à jour.
#  2. Dépôt de l'éditeur : sur Fedora et openSUSE, le dépôt RPM de Google Chrome ; sur Debian, le dépôt APT
#     de VS Code. TAMGA l'ajoute au système avec la clé ; le gestionnaire de paquets l'accepte ; puis il
#     est repris et tout disparaît.
#  3. Reprendre : le service, son utilisateur, le dépôt local et sa déclaration disparaissent ; le logiciel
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

# ------------------------------------------------------------------ serveur HTTPS d'essai
# Autorité de certification d'essai ajoutée au système, puis petit serveur sur https://localhost:8443/.
case "$ID" in
  fedora) sudo cp https/ca.crt /etc/pki/ca-trust/source/anchors/tamga-essai.crt && sudo update-ca-trust ;;
  opensuse*) sudo cp https/ca.crt /etc/pki/trust/anchors/tamga-essai.crt && sudo update-ca-certificates ;;
  arch) sudo trust anchor --store https/ca.crt ;;
  *) sudo cp https/ca.crt /usr/local/share/ca-certificates/tamga-essai.crt && sudo update-ca-certificates ;;
esac > "$OUT/ca.txt" 2>&1
mkdir -p ~/t/www
cp paquets/tamga-essai-1.0.deb ~/t/www/tamga-essai.deb
python3 https/serveur.py ~/t/www > "$OUT/serveur.txt" 2>&1 &
sleep 2
check "serveur HTTPS d'essai (certificat accepté par le système)" curl -fsS -o /dev/null https://localhost:8443/tamga-essai.deb
U=https://localhost:8443/tamga-essai.deb

# ------------------------------------------------------------------ 1. dépôt local
run "logiciel d'essai suivi et installé par TAMGA (1.0)" essai-1 "$T" suivre ajouter "$U" --nom essai --oui
check "tamga-essai 1.0 en place" sh -c 'tamga-essai | grep -Fx "tamga-essai 1.0"'
run "logiciel d'essai confié au système (dépôt local de TAMGA)" essai-systeme "$T" suivre systeme essai
check "minuteur tamga-depot actif" systemctl is-active --quiet tamga-depot.timer
check "service tamga-depot sans erreur" sh -c '! systemctl is-failed --quiet tamga-depot.service'
check "service sous l'utilisateur tamga-depot (sans droits)" sh -c 'getent passwd tamga-depot && systemctl show -p User --value tamga-depot.service | grep -qx tamga-depot'
check "dépôt local déclaré à $M" declared
check "le dépôt appartient au service, pas à l'utilisateur" sh -c 'test "$(stat -c %U /var/lib/tamga/depot)" = tamga-depot'
check "la 1.0 rangée dans le dépôt local" grep -F '"version": "1.0' /var/lib/tamga/etat.json
# La 2.0 paraît (même adresse, nouveau fichier) ; le service passe (le minuteur le ferait seul).
cp ~/t/paquets/tamga-essai-2.0.deb ~/t/www/tamga-essai.deb
run "le service range la nouvelle version" depot sudo systemctl start tamga-depot.service
check "la 2.0 rangée dans le dépôt local" sh -c 'grep -F "\"version\": \"2.0" /var/lib/tamga/etat.json && ! grep -q "\"error\": \"" /var/lib/tamga/etat.json'
sudo journalctl -u tamga-depot.service --no-pager > "$OUT/depot-journal.txt" 2>&1
cp /var/lib/tamga/etat.json "$OUT/" 2> /dev/null
ls -la /var/lib/tamga/depot > "$OUT/depot-contenu.txt" 2>&1
"$T" suivre liste > "$OUT/liste.txt" 2>&1
check "« tamga suivre liste » le dit" grep -F "dépôt local" "$OUT/liste.txt"
"$T" suivre systeme > "$OUT/statut.txt" 2>&1
check "« tamga suivre systeme » montre la version rangée" grep -F "essai" "$OUT/statut.txt"
# Le logiciel n'est plus vérifié par l'utilisateur : c'est le système qui s'en occupe.
"$T" suivre verifier > "$OUT/verifier.txt" 2>&1
check "la vérification de l'utilisateur laisse le logiciel au système" sh -c "! grep -q '^essai ' '$OUT/verifier.txt'"

# Le gestionnaire de paquets du système voit la mise à jour, puis l'installe (mise à jour complète du
# système, comme la ferait la Logithèque).
case $M in
  dnf)
    check "dnf voit la mise à jour" sh -c 'sudo dnf -q check-update --refresh tamga-essai; [ $? = 100 ]'
    run "mise à jour du système par dnf" maj sudo dnf -y upgrade tamga-essai ;;
  zypper)
    sudo zypper --non-interactive refresh > "$OUT/zypper-refresh.txt" 2>&1
    check "zypper voit la mise à jour" sh -c 'zypper --non-interactive list-updates | grep -w tamga-essai'
    run "mise à jour du système par zypper" maj sudo zypper --non-interactive update tamga-essai ;;
  pacman)
    check "pacman voit la mise à jour" sh -c 'sudo pacman -Sy > /dev/null && pacman -Qu | grep -F "tamga-essai"'
    run "mise à jour du système par pacman" maj sudo pacman -Su --noconfirm ;;
  apt)
    sudo apt-get update > "$OUT/apt-update.txt" 2>&1
    check "apt voit la mise à jour" sh -c 'apt list --upgradable 2> /dev/null | grep -F tamga-essai'
    run "mise à jour du système par apt" maj sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --only-upgrade tamga-essai ;;
esac
check "tamga-essai 2.0 installé par le gestionnaire de paquets du système" sh -c 'tamga-essai | grep -Fx "tamga-essai 2.0"'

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

# ------------------------------------------------------------------ 3. reprendre
run "logiciel d'essai repris par TAMGA" essai-reprendre "$T" suivre reprendre essai
check "service et minuteur retirés" sh -c 'test ! -e /etc/systemd/system/tamga-depot.service && test ! -e /etc/systemd/system/tamga-depot.timer'
check "dépôt local et utilisateur tamga-depot retirés" sh -c 'test ! -e /var/lib/tamga && ! getent passwd tamga-depot && test ! -e /etc/tamga'
if declared; then note "ÉCHEC : déclaration du dépôt local encore là"; fail=1; else note "OK : déclaration du dépôt local retirée"; fi
check "le logiciel reste installé" sh -c 'tamga-essai | grep -Fx "tamga-essai 2.0"'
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

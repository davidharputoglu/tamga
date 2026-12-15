#!/usr/bin/env bash
# Dans la machine virtuelle : « Suivre un logiciel » pour de vrai. TAMGA suit des logiciels publiés
# seulement pour Debian / Ubuntu, les convertit pour cette distribution et les installe ; leur fenêtre
# doit s'ouvrir. Puis TAMGA vérifie s'il y a des mises à jour.
# Inside the virtual machine: TAMGA follows Debian/Ubuntu-only software, converts and installs it.

set -u
OUT=~/t/sortie
RES=$OUT/resultat.md
mkdir -p "$OUT"
. /etc/os-release
T=~/t/tamga-cli
chmod +x "$T"
fail=0
echo "### $PRETTY_NAME — suivre un logiciel" > "$RES"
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
  tail -n 15 "$OUT/$f.txt"
}

window() {
  local title=$1 f=$2
  shift 2
  Xvfb :77 -ac -screen 0 1280x800x24 > /dev/null 2>&1 &
  local xp=$! ok=0 i
  sleep 2
  DISPLAY=:77 "$@" > "$OUT/$f.txt" 2>&1 &
  local p=$!
  for i in $(seq 1 90); do
    sleep 1
    if DISPLAY=:77 xwininfo -root -tree 2> /dev/null | grep -qi "$title"; then ok=1; break; fi
  done
  sleep 6
  DISPLAY=:77 xwd -root -silent > "$OUT/$f.xwd" 2> /dev/null || true
  pkill -P $p 2> /dev/null; kill $p 2> /dev/null; sleep 2; pkill -9 -f "$1" 2> /dev/null
  kill $xp 2> /dev/null
  if [ $ok = 1 ]; then note "OK : fenêtre « $title » ouverte"; else note "ÉCHEC : fenêtre « $title » absente (voir $f.txt)"; fail=1; tail -n 20 "$OUT/$f.txt"; fi
}

run "VS Code (dépôt APT de Microsoft, signé) : suivi, conversion, installation" vscode \
  "$T" suivre ajouter "deb [arch=amd64 signed-by=/usr/share/keyrings/microsoft.gpg] https://packages.microsoft.com/repos/code stable main" \
  --paquet code --cle https://packages.microsoft.com/keys/microsoft.asc --oui
window "Visual Studio Code" vscode-fenetre code --disable-gpu --new-window
run "Freebuff (fichier de mises à jour d'Electron, empreinte SHA-512)" freebuff \
  "$T" suivre ajouter https://freebuff.com/api/desktop/updates/linux-x64-deb/latest-linux.yml --oui
window "Freebuff" freebuff-fenetre freebuff
# Paquet .rpm signé, par un lien direct (Google Chrome) : sans dépôt signé, TAMGA vérifie la signature du
# paquet lui-même avec la clé de Google (en-tête dès la recherche, paquet entier au téléchargement).
case "$ID" in
  fedora | opensuse*)
    run "Google Chrome (.rpm signé, lien direct) : signature du paquet vérifiée, installation" chrome \
      "$T" suivre ajouter https://dl.google.com/linux/direct/google-chrome-stable_current_x86_64.rpm \
      --cle https://dl.google.com/linux/linux_signing_key.pub --nom chrome --oui
    if grep -q "signed by Google" "$OUT/chrome.txt"; then note "OK : signature de Google vérifiée"; else note "ÉCHEC : la signature de Google n'est pas indiquée"; fail=1; fi
    if rpm -q google-chrome-stable > /dev/null 2>&1; then note "OK : google-chrome-stable installé"; else note "ÉCHEC : google-chrome-stable absent"; fail=1; fi
    ;;
esac
run "Vérification des mises à jour" verifier "$T" suivre verifier
# Diagnostic : dépendances déclarées par les paquets installés, et ce que TAMGA en pense.
if [ $fail = 1 ]; then
  for p in code freebuff; do
    echo "--- dépendances du paquet installé : $p"
    (pacman -Qi "$p" 2> /dev/null | grep -A6 -i "^depends" ; rpm -qR "$p" 2> /dev/null | head -n 40) | head -n 40
    f=$(ls ~/.cache/tamga/suivi/$p/* 2> /dev/null | head -n1)
    [ -n "$f" ] && "$T" deps "$f" --to "$( [ "$ID" = arch ] && echo arch || echo rpm )" 2>&1 | head -n 60
  done
fi
{ echo; echo '```'; "$T" suivre liste 2>&1; echo '```'; } >> "$RES"
exit $fail

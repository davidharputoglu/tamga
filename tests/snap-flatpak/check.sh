#!/usr/bin/env bash
# Vérifie, sur le système où il tourne, les Snaps et les Flatpaks faits par TAMGA.
# Checks, on the system it runs on, the Snaps and Flatpaks made by TAMGA.
#
#   check.sh <dossier>   (dossier préparé par le travail « fabriquer » de test-snap-flatpak.yml)
#
# <dossier>/snap-classic/  Snaps classiques : hello, htop
# <dossier>/snap-strict/   Snaps fermés : hello, htop, galculator (GTK), x11-apps (xeyes)
# <dossier>/flatpak/       Flatpaks : hello, htop, galculator, x11-apps
# <dossier>/needs.txt      glibc demandée par chaque programme (« htop 2.38 »)
#
# Ce qui est attendu :
#  - Snap fermé et Flatpak : marchent partout (leur base est la même sur toutes les distributions) ;
#  - Snap classique : marche si la glibc du système est au moins celle que demande le programme
#    (c'est ce que dit l'avertissement de TAMGA).
# Les programmes à fenêtres (galculator, xeyes) sont lancés dans un écran virtuel (Xvfb) :
# il faut que leur fenêtre apparaisse.

set -u
D="$(cd "$1" && pwd)"
# Bus de session (snap run en a besoin pour ranger le programme dans son groupe de contrôle).
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ] && [ -S "/run/user/$(id -u)/bus" ]; then
  export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
SUDO=sudo
[ "$(id -u)" = 0 ] && SUDO=
PASS=0
FAIL=0
SUMMARY=()

say() { echo; echo "### $*"; }

# check <nom> <attendu : marche|refus> <commande…>
check() {
  local name=$1 expect=$2
  shift 2
  local got
  if "$@" > /tmp/tamga-check.log 2>&1; then got=marche; else got=refus; fi
  if [ "$got" = "$expect" ]; then
    PASS=$((PASS + 1))
    SUMMARY+=("OK      $name (attendu : $expect)")
  else
    FAIL=$((FAIL + 1))
    SUMMARY+=("ÉCHEC   $name (attendu : $expect, obtenu : $got)")
    echo "----- $name : sortie -----"
    tail -n 30 /tmp/tamga-check.log
  fi
}

# window <titre> <commande…> : la fenêtre <titre> apparaît-elle dans un écran virtuel ?
window() {
  local title=$1
  shift
  Xvfb :77 -ac -screen 0 1024x768x24 > /tmp/tamga-xvfb.log 2>&1 &
  local xp=$!
  sleep 2
  DISPLAY=:77 "$@" > /tmp/tamga-gui.log 2>&1 &
  local p=$! ok=1 i
  for i in $(seq 1 60); do
    sleep 1
    if DISPLAY=:77 xwininfo -root -tree 2>/dev/null | grep -qi "\"$title\""; then ok=0; break; fi
    kill -0 "$p" 2>/dev/null || break
  done
  kill "$p" 2>/dev/null
  sleep 1
  kill -9 "$p" 2>/dev/null
  kill "$xp" 2>/dev/null
  wait "$xp" 2>/dev/null
  if [ $ok != 0 ]; then
    echo "----- fenêtre « $title » absente ; sortie du programme -----"
    tail -n 30 /tmp/tamga-gui.log
  fi
  return $ok
}

ver_ge() { [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" = "$2" ]; }

GLIBC=$(ldd --version 2>&1 | head -n1 | grep -o '[0-9]\+\.[0-9]\+$')
say "Système : $(. /etc/os-release && echo "$PRETTY_NAME") — glibc $GLIBC"

# ------------------------------------------------------------------ Snap
if command -v snap > /dev/null; then
  say "snapd $(snap version | awk '/^snapd/ {print $2}')"
  $SUDO snap wait system seed.loaded
  # Snaps classiques
  # Un Snap classique utilise la glibc du système : il marche si elle est assez récente.
  expect_for() {
    local need
    need=$(awk -v p="$1" '$1 == p {print $2}' "$D/needs.txt")
    if [ -z "$need" ] || [ "$need" = null ] || ver_ge "$GLIBC" "$need"; then echo marche; else echo refus; fi
  }
  need_of() { awk -v p="$1" '$1 == p {print $2}' "$D/needs.txt"; }
  $SUDO snap install --dangerous --classic "$D"/snap-classic/hello_*.snap
  check "Snap classique hello (demande glibc $(need_of hello))" "$(expect_for hello)" sh -c '/snap/bin/hello | grep "Hello, world"'
  $SUDO snap install --dangerous --classic "$D"/snap-classic/htop_*.snap
  check "Snap classique htop (demande glibc $(need_of htop))" "$(expect_for htop)" /snap/bin/htop --version
  $SUDO snap remove hello htop
  # Snaps fermés
  for s in hello htop galculator x11-apps; do
    $SUDO snap install --dangerous "$D"/snap-strict/${s}_*.snap || echo "installation du Snap fermé $s : échec"
  done
  snap list
  echo "--- connexions du Snap galculator"
  snap connections galculator
  check "Snap fermé hello" marche sh -c '/snap/bin/hello | grep "Hello, world"'
  check "Snap fermé htop" marche /snap/bin/htop --version
  check "Snap fermé galculator (GTK, fenêtre)" marche window galculator /snap/bin/galculator
  check "Snap fermé x11-apps.xeyes (X11, fenêtre)" marche window xeyes /snap/bin/x11-apps.xeyes
  if [ "${SUMMARY[-2]:0:5}" != "OK   " ]; then
    echo "--- galculator : contenu de \$SNAP/gnome-platform vu du Snap"
    snap run --shell galculator -c 'ls "$SNAP/gnome-platform" | head -n 5; ls "$SNAP/gnome-platform/usr/lib/x86_64-linux-gnu/libX11.so.6"' 2>&1 | tail -n 8
    echo "--- essai après « snap connect » de la plateforme GNOME"
    $SUDO snap connect galculator:gnome-46-2404 gnome-46-2404:gnome-46-2404 2>&1 | tail -n 3
    snap connections galculator | grep -i gnome
    check "Snap fermé galculator après snap connect (diagnostic)" marche window galculator /snap/bin/galculator
  fi
else
  SUMMARY+=("ÉCHEC   snapd absent")
  FAIL=$((FAIL + 1))
fi

# ------------------------------------------------------------------ Flatpak
if command -v flatpak > /dev/null; then
  say "$(flatpak --version)"
  flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  for f in hello htop galculator x11-apps; do
    flatpak install --user -y --noninteractive "$D"/flatpak/${f}-*.flatpak || echo "installation du Flatpak $f : échec"
  done
  flatpak list --user --columns=application,branch,runtime
  check "Flatpak hello" marche sh -c 'flatpak run local.tamga.hello | grep "Hello, world"'
  check "Flatpak htop" marche flatpak run local.tamga.htop --version
  check "Flatpak galculator (base GNOME, fenêtre)" marche window galculator flatpak run local.tamga.galculator
  check "Flatpak x11-apps / xeyes (fenêtre)" marche window xeyes flatpak run --command=xeyes local.tamga.x11_apps
else
  SUMMARY+=("ÉCHEC   flatpak absent")
  FAIL=$((FAIL + 1))
fi

say "Résultat sur $(. /etc/os-release && echo "$PRETTY_NAME") : $PASS bon(s), $FAIL échec(s)"
printf '%s\n' "${SUMMARY[@]}"
# Résumé : celui de GitHub Actions, ou le fichier RESULT_FILE (machine virtuelle, voir tests/vm).
for f in "${GITHUB_STEP_SUMMARY:-}" "${RESULT_FILE:-}"; do
  [ -n "$f" ] || continue
  { echo "### $(. /etc/os-release && echo "$PRETTY_NAME") (glibc $GLIBC)"; echo '```'; printf '%s\n' "${SUMMARY[@]}"; echo '```'; } >> "$f"
done
[ "$FAIL" = 0 ]

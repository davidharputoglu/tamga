#!/usr/bin/env bash
# Dans la machine virtuelle : installe un paquet fait par TAMGA avec l'outil de la distribution,
# lance le programme de son menu (fichier .desktop) dans un écran virtuel et vérifie que sa
# fenêtre s'ouvre. Une capture d'écran est rangée dans ~/t/sortie.
# Inside the virtual machine: installs a package made by TAMGA with the distribution's own tool,
# starts the program from its menu entry in a virtual screen and checks that its window opens.
#
#   app.sh <paquet> <titre de la fenêtre attendue>

set -u
PKG=$(readlink -f "$1")
TITLE=$2
. /etc/os-release
OUT=~/t/sortie
mkdir -p "$OUT"
RES="$OUT/resultat.md"
NAME="$PRETTY_NAME"
ok=0
note() { echo "$*"; echo "- $*" >> "$RES"; }
{ echo "### $NAME — $(basename "$PKG")"; echo; } > "$RES"

# ------------------------------------------------------------------ installation
case "$PKG" in
  *.rpm)
    files=$(rpm -qlp "$PKG" 2> /dev/null)
    if [ "$ID" = fedora ]; then
      sudo dnf -y install "$PKG" > "$OUT/installation.txt" 2>&1
    else
      sudo zypper --non-interactive install --allow-unsigned-rpm "$PKG" > "$OUT/installation.txt" 2>&1
    fi ;;
  *.deb)
    files=$(dpkg-deb -c "$PKG" | awk '{print $6}' | sed 's|^\.||')
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y "$PKG" > "$OUT/installation.txt" 2>&1 ;;
  *.pkg.tar.*)
    files=$(pacman -Qlp "$PKG" | awk '{print "/" $2}' | sed 's|^//|/|')
    sudo pacman -U --noconfirm "$PKG" > "$OUT/installation.txt" 2>&1 ;;
  *) echo "format non prévu : $PKG"; exit 2 ;;
esac
irc=$?
tail -n 15 "$OUT/installation.txt"
if [ $irc != 0 ]; then
  note "ÉCHEC : installation refusée (code $irc), voir installation.txt"
  exit 1
fi
note "OK : paquet installé par l'outil de la distribution"

# ------------------------------------------------------------------ programme du menu
desk=$(echo "$files" | grep -E '^/usr/share/applications/[^/]+\.desktop$' | head -n1)
if [ -z "$desk" ]; then
  note "ÉCHEC : pas d'entrée de menu dans le paquet"
  exit 1
fi
exe=$(grep -m1 '^Exec=' "$desk" | cut -d= -f2- | sed -E 's/ ?%[fFuUdDnNickvm]//g')
note "Entrée de menu : $desk → \`$exe\`"
for f in $(echo "$files" | grep -E '/chrome-sandbox$'); do
  note "Bac à sable de Chromium : $f, $(stat -c '%A %U' "$f")"
done
for f in $(echo "$files" | grep -E '^/usr/bin/[^/]+$'); do
  [ -e "$f" ] && note "Commande : $f → $(readlink -f "$f")"
done

# ------------------------------------------------------------------ fenêtre
Xvfb :77 -ac -screen 0 1280x800x24 > /dev/null 2>&1 &
xp=$!
sleep 2
DISPLAY=:77 sh -c "exec $exe" > "$OUT/programme.txt" 2>&1 &
p=$!
for i in $(seq 1 120); do
  sleep 1
  if DISPLAY=:77 xwininfo -root -tree 2> /dev/null | grep -qi "\"$TITLE"; then ok=1; break; fi
  kill -0 "$p" 2> /dev/null || break
done
if [ $ok = 1 ]; then
  sleep 8   # le temps que la fenêtre se dessine
  note "OK : fenêtre « $TITLE » ouverte au bout de ${i} s"
else
  note "ÉCHEC : fenêtre « $TITLE » absente (voir programme.txt)"
  DISPLAY=:77 xwininfo -root -tree 2> /dev/null | grep '"' | head -n 20
fi
DISPLAY=:77 xwd -root -silent > "$OUT/ecran.xwd" 2> /dev/null || true
kill "$p" 2> /dev/null
sleep 2
pkill -9 -P "$p" 2> /dev/null
kill -9 "$p" 2> /dev/null
kill "$xp" 2> /dev/null
echo "----- programme : fin de sa sortie -----"
tail -n 40 "$OUT/programme.txt"
[ $ok = 1 ]

#!/usr/bin/env bash
# Dans la machine virtuelle : des codes sources qui ont besoin d'outils et de bibliothèques absents du
# système (compilateur, cmake, meson, zlib, glib, ncurses…). TAMGA les trouve — dans le projet, ou dans
# l'erreur de la fabrication —, les installe, fabrique le programme, en fait un paquet ; le paquet est
# installé par le gestionnaire du système, puis le programme est lancé.
# Inside the virtual machine: sources that need missing build tools and libraries.

set -u
OUT=~/t/sortie
RES=$OUT/resultat.md
mkdir -p "$OUT"
. /etc/os-release
T=~/t/tamga-cli
chmod +x "$T"
fail=0
echo "### $PRETTY_NAME — codes sources et outils de fabrication" > "$RES"
note() { echo "$*"; echo "- $*" >> "$RES"; }

case "$ID" in
  fedora) INST="sudo dnf -y install"; GET="$INST" ;;
  opensuse*) INST="sudo zypper --non-interactive install --allow-unsigned-rpm"; GET="sudo zypper --non-interactive install" ;;
  arch) INST="sudo pacman -U --noconfirm"; GET="sudo pacman -S --needed --noconfirm" ;;
  *) INST="sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y"; GET="$INST" ;;
esac

essai() {
  local dir=$1 cmd=$2 want=$3 label=$4 args=${5:-}
  rm -rf "$OUT/paquets-$cmd" && mkdir -p "$OUT/paquets-$cmd"
  "$T" capture "$dir" --json > "$OUT/$cmd-recette.json" 2>&1
  if "$T" capture "$dir" --yes --out "$OUT/paquets-$cmd/" > "$OUT/$cmd.txt" 2>&1; then
    f=$(ls "$OUT"/paquets-$cmd/* 2> /dev/null | head -n1)
    if [ -n "$f" ] && $INST "$f" > "$OUT/$cmd-installation.txt" 2>&1 && "$cmd" $args 2>&1 | tee "$OUT/$cmd-sortie.txt" | grep -q "$want"; then
      note "OK : $label → $(basename "$f") → « $(head -n1 "$OUT/$cmd-sortie.txt") »"
      return
    fi
  fi
  note "ÉCHEC : $label (voir $cmd.txt)"
  fail=1
  tail -n 40 "$OUT/$cmd.txt"
  tail -n 15 "$OUT/$cmd-installation.txt" 2> /dev/null
}

cp -r ~/t/sources ~/src
essai ~/src/deps-cmake deps-cmake "deps-cmake ok" "CMake + zlib (pkg_check_modules)"
essai ~/src/deps-meson deps-meson "deps-meson ok" "Meson + glib (dependency())"
essai ~/src/deps-header deps-header "deps-header ok" "Makefile sans déclaration : ncurses.h lu dans l'erreur du compilateur"
# Un vrai projet : nsxiv (visionneuse d'images) a besoin d'Imlib2, de X11, de Xft…
if git clone -q --depth 1 https://github.com/nsxiv/nsxiv ~/src/nsxiv > /dev/null 2>&1 || { (command -v git || $GET git) > /dev/null 2>&1; git clone -q --depth 1 https://github.com/nsxiv/nsxiv ~/src/nsxiv; }; then
  essai ~/src/nsxiv nsxiv "nsxiv" "nsxiv (vrai projet : Imlib2, X11, Xft, libexif)" -v
else
  note "ÉCHEC : nsxiv non téléchargé"
  fail=1
fi
# Un lien, rien d'autre (0.1.16) : TAMGA télécharge le code source (dernière version publiée), installe
# ce qui manque (Go), fabrique, fait le paquet et l'installe — avec UN SEUL mot de passe (une seule
# session administrateur pour toutes les étapes).
if "$T" capture https://github.com/junegunn/fzf --install -v > "$OUT/fzf-lien.txt" 2>&1 && fzf --version 2>&1 | tee "$OUT/fzf-sortie.txt" | grep -qE "^[0-9]"; then
  sessions=$(grep -c "ouverture de la session" "$OUT/fzf-lien.txt")
  admin=$(grep -c "\[administrateur\] \$ " "$OUT/fzf-lien.txt")
  if [ "$sessions" = 1 ] && [ "$admin" -ge 2 ]; then
    note "OK : lien GitHub → fzf $(head -n1 "$OUT/fzf-sortie.txt") installé en une fois ($admin commandes d'administrateur, 1 seule session)"
  else
    note "ÉCHEC : lien GitHub (fzf) : $sessions session(s), $admin commande(s) d'administrateur"
    fail=1
  fi
else
  note "ÉCHEC : lien GitHub (fzf) (voir fzf-lien.txt)"
  fail=1
  grep -v "^\[" "$OUT/fzf-lien.txt" | tail -n 40
fi
exit $fail

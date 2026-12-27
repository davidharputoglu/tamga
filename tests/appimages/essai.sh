#!/usr/bin/env bash
# Mettre à jour ses AppImage, avec une vraie AppImage (linuxdeploy) : TAMGA la trouve dans ~/Applications,
# lit où paraissent ses nouvelles versions, voit qu'elle n'est pas à jour (un octet ajouté change son
# empreinte), télécharge la nouvelle, la vérifie, la met à la même place et garde l'ancienne de côté ;
# puis « ancienne » la remet, et « corbeille » met l'ancienne à la Corbeille.
# Updating AppImages with a real AppImage (linuxdeploy).
set -eu
T=${T:-tamga-cli}
A=~/Applications
mkdir -p "$A"
F="$A/linuxdeploy-x86_64.AppImage"
curl -fsSL -o "$F" https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
chmod +x "$F"
NEW=$(sha256sum "$F" | cut -d' ' -f1)
printf 'x' >> "$F"
OLD=$(sha256sum "$F" | cut -d' ' -f1)

echo "== liste"
"$T" appimages liste 2> liste.txt | tee liste-out.txt
cat liste.txt
grep -q "linuxdeploy" liste-out.txt
if grep -q "? (tamga appimages source" liste.txt; then
  echo "Pas d'information de mise à jour dans l'AppImage : projet GitHub donné à la main."
  "$T" appimages source "$F" https://github.com/linuxdeploy/linuxdeploy
fi

echo "== verifier"
"$T" appimages verifier | tee verif.txt
grep -q "nouvelle version" verif.txt

echo "== maj"
"$T" appimages maj 2> maj.txt | tee maj-out.txt
cat maj.txt
[ "$(sha256sum "$F" | cut -d' ' -f1)" = "$NEW" ] || { echo "ÉCHEC : la nouvelle version n'est pas en place"; exit 1; }
[ -x "$F" ] || { echo "ÉCHEC : la nouvelle version n'est pas exécutable"; exit 1; }
ls ~/.local/share/tamga/appimages-anciennes/ | grep -q linuxdeploy

echo "== verifier (à jour)"
"$T" appimages verifier | tee verif2.txt
grep -q "à jour" verif2.txt

echo "== ancienne"
"$T" appimages ancienne linuxdeploy-x86_64.AppImage
[ "$(sha256sum "$F" | cut -d' ' -f1)" = "$OLD" ] || { echo "ÉCHEC : l'ancienne version n'est pas revenue"; exit 1; }

echo "== maj puis corbeille"
"$T" appimages maj linuxdeploy-x86_64.AppImage
[ "$(sha256sum "$F" | cut -d' ' -f1)" = "$NEW" ]
"$T" appimages corbeille linuxdeploy-x86_64.AppImage
ls ~/.local/share/Trash/files/ | grep -q linuxdeploy || gio list trash:// 2>/dev/null | grep -q linuxdeploy
[ -z "$(ls ~/.local/share/tamga/appimages-anciennes/ 2>/dev/null)" ]

echo "== la nouvelle version marche"
APPIMAGE_EXTRACT_AND_RUN=1 "$F" --version 2>&1 | head -n 3
echo "OK : mise à jour, retour à l'ancienne, Corbeille"

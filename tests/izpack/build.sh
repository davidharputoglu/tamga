#!/bin/sh
# Fabrique l'installateur IzPack de test (Maven et Java nécessaires).
# Usage : sh tests/izpack/build.sh <BonjourTamga.jar> <dossier de sortie>
set -e
here=$(cd "$(dirname "$0")" && pwd)
cp "$1" "$here/src/izpack/payload/bonjour.jar"
mkdir -p "$2"
# Maven Central limite parfois le nombre de téléchargements (HTTP 429) : on réessaie après une pause.
ok=0
for essai in 1 2 3 4; do
  if (cd "$here" && mvn -q -B package); then ok=1; break; fi
  echo "Maven : échec (essai $essai), nouvel essai dans 60 s…"
  sleep 60
done
[ "$ok" = 1 ] || exit 1
cp "$here"/target/bonjour-izpack-installer-*.jar "$2"/
rm -f "$here/src/izpack/payload/bonjour.jar"
ls -la "$2"

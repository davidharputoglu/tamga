#!/bin/sh
# Fabrique l'installateur IzPack de test (Maven et Java nécessaires).
# Usage : sh tests/izpack/build.sh <BonjourTamga.jar> <dossier de sortie>
set -e
here=$(cd "$(dirname "$0")" && pwd)
cp "$1" "$here/src/izpack/payload/bonjour.jar"
mkdir -p "$2"
(cd "$here" && mvn -q -B package)
cp "$here"/target/bonjour-izpack-installer-*.jar "$2"/
rm -f "$here/src/izpack/payload/bonjour.jar"
ls -la "$2"

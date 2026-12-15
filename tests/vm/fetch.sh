#!/usr/bin/env bash
# Télécharge le paquet d'un logiciel : soit son adresse directe, soit son fichier de mises à jour
# « latest-linux.yml » (celui des programmes Electron) ; dans ce cas l'empreinte SHA-512 qu'il
# donne est vérifiée.
# Downloads a program's package: either its direct address, or its “latest-linux.yml” update file
# (Electron programs); then the SHA-512 it gives is checked.
#
#   fetch.sh <adresse> <dossier>

set -euo pipefail
SRC=$1
DIR=$2
mkdir -p "$DIR"
# Valeur d'une clé de premier niveau (non indentée) du fichier YAML.
val() { awk -v k="$1" 'index($0, k ":") == 1 {v = $2; gsub(/^["\x27]|["\x27]$/, "", v); print v; exit}' "$2"; }

case "$SRC" in
  *.yml | *.yaml | *.yml\?* | *.yaml\?*)
    curl -fsSL --retry 5 -o "$DIR/feed.yml" "$SRC"
    echo "Fichier de mises à jour :"
    grep -E '^(version|path|releaseDate):' "$DIR/feed.yml" || true
    path=$(val path "$DIR/feed.yml")
    sha=$(val sha512 "$DIR/feed.yml")
    case "$path" in
      http://* | https://*) url=$path ;;
      *) url="${SRC%/*}/$path" ;;
    esac
    name=$(basename "${path%%\?*}")
    curl -fL --retry 5 -o "$DIR/$name" "$url"
    got=$(sha512sum "$DIR/$name" | cut -d' ' -f1)
    want=$(echo "$sha" | base64 -d | od -An -v -tx1 | tr -d ' \n')
    if [ "$got" != "$want" ]; then
      echo "Empreinte SHA-512 différente de celle du fichier de mises à jour : fichier refusé."
      exit 1
    fi
    echo "Empreinte SHA-512 vérifiée : $name"
    rm "$DIR/feed.yml" ;;
  *)
    (cd "$DIR" && curl -fL --retry 5 -OJ "$SRC") ;;
esac
ls -la "$DIR"

#!/bin/sh
# Test de « tamga update » sous Linux (utilisé par .github/workflows/test-update.yml).
# Une « nouvelle version » est servie sur cette machine : le fichier publié qui correspond à cette
# installation, annoncé avec un numéro de construction plus grand. TAMGA doit le télécharger,
# vérifier son empreinte SHA-256 et l'installer ; une empreinte fausse doit être refusée.
#
# Utilisation : sh tests/update/linux.sh <commande tamga> [fichier remplacé par la mise à jour]
set -eu
TAMGA=$1
WATCH=${2:-$(command -v tamga)}
WORK=$(mktemp -d)
cd "$WORK"

# Ce que TAMGA lit sur GitHub, et le fichier qui convient à cette installation.
"$TAMGA" update --json > info.json
cat info.json
asset=$(python3 -c 'import json; print(json.load(open("info.json"))["asset"] or "")')
method=$(python3 -c 'import json; print(json.load(open("info.json"))["current"]["method"])')
echo "installation : $method — fichier de mise à jour : $asset"
[ -n "$asset" ] || { echo "ÉCHEC : aucun fichier de mise à jour pour cette installation"; exit 1; }

mkdir srv
curl -fsSL -o "srv/$asset" "https://github.com/davidharputoglu/tamga/releases/latest/download/$asset"
annonce() {
  python3 - "$asset" "$1" <<'PY'
import hashlib, json, sys
name, good = sys.argv[1], sys.argv[2] == "1"
latest = json.load(open("info.json"))["latest"]
latest["build"] += 1
digest = hashlib.sha256(open("srv/" + name, "rb").read()).hexdigest() if good else "0" * 64
latest["files"] = {name: digest}
json.dump(latest, open("srv/latest.json", "w"))
PY
}
annonce 1
python3 -m http.server 8765 --bind 127.0.0.1 --directory srv >/dev/null 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
sleep 2
export TAMGA_UPDATE_BASE=http://127.0.0.1:8765

"$TAMGA" update --check
before=$(stat -c '%i %Z' "$WATCH")
sleep 1
"$TAMGA" update --yes
after=$(stat -c '%i %Z' "$WATCH")
echo "$WATCH — avant : $before — après : $after"
[ "$before" != "$after" ] || { echo "ÉCHEC : $WATCH n'a pas été remplacé"; exit 1; }
"$TAMGA" --version

# Empreinte fausse : la mise à jour est refusée et rien n'est remplacé.
annonce 0
before=$(stat -c '%i %Z' "$WATCH")
if "$TAMGA" update --yes; then echo "ÉCHEC : une empreinte fausse a été acceptée"; exit 1; fi
after=$(stat -c '%i %Z' "$WATCH")
[ "$before" = "$after" ] || { echo "ÉCHEC : $WATCH a été modifié malgré l'empreinte fausse"; exit 1; }
echo "mise à jour ($method) : OK"

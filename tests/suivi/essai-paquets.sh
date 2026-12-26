#!/usr/bin/env bash
# Sur la machine de GitHub, avant de démarrer la machine virtuelle : prépare un petit logiciel d'essai en
# deux versions (paquets .deb « tamga-essai » 1.0 et 2.0) et de quoi le servir en HTTPS sur la machine
# virtuelle (autorité de certification d'essai, certificat pour « localhost », petit serveur).
# Le test ne dépend ainsi d'aucun site extérieur pour les versions : la 2.0 paraît quand on le décide.
# On the GitHub runner: a tiny test program in two versions, and what is needed to serve it over HTTPS.

set -euo pipefail
D=$(mkdir -p "$1" && cd "$1" && pwd)
mkdir -p "$D/paquets" "$D/https"
for v in 1.0 2.0; do
  r=$(mktemp -d)
  mkdir -p "$r/DEBIAN" "$r/usr/bin" "$r/usr/share/doc/tamga-essai"
  printf '#!/bin/sh\necho "tamga-essai %s"\n' "$v" > "$r/usr/bin/tamga-essai"
  chmod 755 "$r/usr/bin/tamga-essai"
  echo "Logiciel d'essai de TAMGA, version $v." > "$r/usr/share/doc/tamga-essai/LISEZMOI"
  cat > "$r/DEBIAN/control" << CTL
Package: tamga-essai
Version: $v
Architecture: all
Maintainer: TAMGA <test@tamga.invalid>
Section: utils
Priority: optional
Description: Logiciel d'essai de TAMGA
 Petit programme qui affiche sa version, pour les tests des mises à jour.
CTL
  dpkg-deb --root-owner-group --build "$r" "$D/paquets/tamga-essai-$v.deb" > /dev/null
  rm -rf "$r"
done
cd "$D/https"
openssl req -x509 -newkey rsa:2048 -nodes -days 3 -subj "/CN=TAMGA essai CA" -keyout ca.key -out ca.crt \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" 2> /dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=localhost" -keyout srv.key -out srv.csr 2> /dev/null
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n' > ext.cnf
openssl x509 -req -in srv.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 3 -out srv.crt -extfile ext.cnf 2> /dev/null
rm -f ca.key srv.csr ext.cnf ca.srl
cat > serveur.py << 'PY'
# Serveur HTTPS d'essai : sert un dossier sur https://localhost:8443/
import http.server, os, ssl, sys
here = os.path.dirname(os.path.abspath(__file__))
os.chdir(sys.argv[1])
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 8443), http.server.SimpleHTTPRequestHandler)
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.load_cert_chain(os.path.join(here, "srv.crt"), os.path.join(here, "srv.key"))
srv.socket = ctx.wrap_socket(srv.socket, server_side=True)
srv.serve_forever()
PY
ls -la "$D/paquets" "$D/https"

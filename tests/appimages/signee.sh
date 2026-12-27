#!/usr/bin/env bash
# AppImage signée par appimagetool (--sign) : TAMGA lit la signature intégrée, la vérifie (« Signée par »),
# et voit quand le fichier a été modifié après signature.
# Signed AppImage (appimagetool --sign): TAMGA reads and verifies the embedded signature.
set -eu
T=${T:-tamga-cli}
export GNUPGHOME=$PWD/gnupg
mkdir -p "$GNUPGHOME" && chmod 700 "$GNUPGHOME"
gpg --batch --pinentry-mode loopback --passphrase '' --quick-gen-key "Éditeur d'essai <essai@example.org>" rsa3072 sign never
FP=$(gpg --batch --with-colons --list-secret-keys | awk -F: '/^fpr/ {print $10; exit}')
curl -fsSL -o appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x appimagetool
mkdir -p Essai.AppDir/usr/bin
printf '#!/bin/sh\necho essai\n' > Essai.AppDir/usr/bin/essai
chmod +x Essai.AppDir/usr/bin/essai
printf '#!/bin/sh\nexec "$(dirname "$0")/usr/bin/essai" "$@"\n' > Essai.AppDir/AppRun
chmod +x Essai.AppDir/AppRun
printf '[Desktop Entry]\nType=Application\nName=Essai\nExec=essai\nIcon=essai\nCategories=Utility;\nX-AppImage-Version=1.0\n' > Essai.AppDir/essai.desktop
python3 -c "import base64,sys; sys.stdout.buffer.write(base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='))" > Essai.AppDir/essai.png
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 ./appimagetool --sign --sign-key "$FP" Essai.AppDir Essai-1.0-x86_64.AppImage
"$T" analyze Essai-1.0-x86_64.AppImage | tee analyse.txt
grep -q "Signée par / signed by : .*essai@example.org" analyse.txt
grep -q "vérifiée / verified" analyse.txt
"$T" analyze Essai-1.0-x86_64.AppImage --json | python3 -c "import json,sys; s=json.load(sys.stdin)['signature']; assert s['valid'] and s['fingerprint'], s; print('signature', s['fingerprint'])"
# Un octet changé à la fin (dans le système de fichiers) : la signature ne correspond plus.
printf 'x' >> Essai-1.0-x86_64.AppImage
"$T" analyze Essai-1.0-x86_64.AppImage | tee analyse2.txt
grep -q "ne correspond pas au fichier" analyse2.txt
echo "OK : AppImage signée par appimagetool — signature lue et vérifiée, modification vue"

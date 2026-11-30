#!/bin/sh
# Fabrique les .jar de test de TAMGA (programme à fenêtres avec icône, sans icône, console Java 8).
# Builds TAMGA's test jars. Usage : sh tests/java/build.sh <dossier de sortie>
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=$(mkdir -p "$1" && cd "$1" && pwd)
tmp=$(mktemp -d)
cd "$tmp"
javac --release 17 -d gui "$here/demo/Hello.java"
cp "$here/../../src/assets/logo.png" gui/icon.png
printf 'Main-Class: demo.Hello\nImplementation-Title: Bonjour TAMGA\nImplementation-Version: 2.4.1\nImplementation-Vendor: Projet TAMGA\n' > m1.txt
jar cfm "$out/BonjourTamga-2.4.1.jar" m1.txt -C gui .
rm gui/icon.png
printf 'Main-Class: demo.Hello\nImplementation-Title: Sans Icone\nImplementation-Version: 1.0\n' > m2.txt
jar cfm "$out/SansIcone-1.0.jar" m2.txt -C gui .
javac --release 8 -d cli "$here/demo/Cli.java" 2>/dev/null
printf 'Main-Class: demo.Cli\n' > m3.txt
jar cfm "$out/outil-cli-0.3.jar" m3.txt -C cli .
rm -rf "$tmp"
ls -la "$out"

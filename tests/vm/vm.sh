#!/usr/bin/env bash
# Démarre une vraie distribution dans une machine virtuelle (QEMU/KVM, image « cloud » officielle),
# y copie un dossier de test et y lance une commande, en tant qu'utilisateur ordinaire (« tester »,
# qui peut utiliser sudo). Sert aux tests qui ont besoin d'un vrai système (snapd demande systemd,
# une fenêtre doit s'ouvrir…).
# Boots a real distribution in a virtual machine (QEMU/KVM, official cloud image), copies a test
# folder into it and runs a command there as an ordinary user (“tester”, with sudo).
#
#   vm.sh <fedora|debian12|debian13|arch|opensuse|ubuntu> <dossier> <commande>
#
# Dans la machine : le dossier est dans ~/t (avec prepare.sh et app.sh de tests/vm), la commande
# y est lancée. Ce qu'elle range dans ~/t/sortie revient dans ./sortie-<distribution> ; le fichier
# ~/t/sortie/resultat.md est ajouté au résumé de GitHub Actions.

set -euo pipefail
DISTRO=$1
FILES=$(cd "$2" && pwd)
CMD=$3
HERE=$(cd "$(dirname "$0")" && pwd)
OUT="$PWD/sortie-$DISTRO"
W=$(mktemp -d)

say() { echo; echo "=== $*"; }

# ------------------------------------------------------------------ image officielle
case $DISTRO in
  fedora)
    url=
    for v in 45 44 43; do
      base="https://download.fedoraproject.org/pub/fedora/linux/releases/$v/Cloud/x86_64/images/"
      name=$(curl -fsSL --retry 3 "$base" 2> /dev/null | grep -o 'Fedora-Cloud-Base-Generic-[^"<>]*\.x86_64\.qcow2' | head -n1 || true)
      if [ -n "$name" ]; then url="$base$name"; break; fi
    done
    [ -n "$url" ] || { echo "image Fedora introuvable"; exit 1; } ;;
  debian12) url=https://cloud.debian.org/images/cloud/bookworm/latest/debian-12-generic-amd64.qcow2 ;;
  debian13) url=https://cloud.debian.org/images/cloud/trixie/latest/debian-13-generic-amd64.qcow2 ;;
  arch) url=https://geo.mirror.pkgbuild.com/images/latest/Arch-Linux-x86_64-cloudimg.qcow2 ;;
  opensuse) url=https://download.opensuse.org/tumbleweed/appliances/openSUSE-Tumbleweed-Minimal-VM.x86_64-Cloud.qcow2 ;;
  ubuntu) url=https://cloud-images.ubuntu.com/noble/current/noble-server-cloudimg-amd64.img ;;
  *) echo "distribution inconnue : $DISTRO"; exit 2 ;;
esac

say "Image : $url"
curl -fL --retry 5 --retry-delay 10 -o "$W/disk.qcow2" "$url"
qemu-img resize -q "$W/disk.qcow2" 40G

# ------------------------------------------------------------------ cloud-init
ssh-keygen -q -t ed25519 -N '' -f "$W/key"
cat > "$W/user-data" << EOF
#cloud-config
users:
  - name: tester
    sudo: ALL=(ALL) NOPASSWD:ALL
    shell: /bin/bash
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$W/key.pub")
growpart:
  mode: auto
  devices: ['/']
resize_rootfs: true
EOF
printf 'instance-id: tamga-%s\nlocal-hostname: tamga-%s\n' "$DISTRO" "$DISTRO" > "$W/meta-data"
cloud-localds "$W/seed.img" "$W/user-data" "$W/meta-data"

say "Démarrage de la machine virtuelle"
qemu-system-x86_64 -enable-kvm -cpu host -m 8192 -smp 4 \
  -drive file="$W/disk.qcow2",if=virtio \
  -drive file="$W/seed.img",if=virtio,format=raw \
  -netdev user,id=n0,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=n0 \
  -display none -serial file:"$W/serial.log" -daemonize -pidfile "$W/qemu.pid"

OPTS=(-i "$W/key" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR)
S() { ssh "${OPTS[@]}" -p 2222 -o ConnectTimeout=10 -o ServerAliveInterval=30 tester@127.0.0.1 "$@"; }

up=0
for i in $(seq 1 90); do
  if S true 2> /dev/null; then up=1; break; fi
  sleep 10
done
if [ $up = 0 ]; then
  echo "La machine ne répond pas ; fin du journal de démarrage :"
  tail -n 80 "$W/serial.log"
  exit 1
fi
S 'sudo cloud-init status --wait > /dev/null 2>&1 || true; . /etc/os-release; echo "$PRETTY_NAME"; uname -r; df -h /'

# ------------------------------------------------------------------ test
say "Test : $CMD"
S 'rm -rf ~/t && mkdir -p ~/t/sortie'
tar -C "$FILES" -cf - . | S 'tar -C ~/t -xf -'
tar -C "$HERE" -cf - prepare.sh app.sh | S 'tar -C ~/t -xf -'
rc=0
S "cd ~/t && DISTRO=$DISTRO $CMD" || rc=$?
mkdir -p "$OUT"
S 'tar -C ~/t/sortie -cf - .' | tar -C "$OUT" -xf - || true
[ -f "$OUT/resultat.md" ] && cat "$OUT/resultat.md" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
kill "$(cat "$W/qemu.pid")" 2> /dev/null || true
exit $rc

#!/usr/bin/env bash
# Dans la machine virtuelle : installe ce dont un test a besoin, avec les outils de la distribution.
# Inside the virtual machine: installs what a test needs, with the distribution's own tools.
#
#   prepare.sh [x] [bureau] [snap] [flatpak]
#     x        écran virtuel (Xvfb), xwininfo (liste des fenêtres), xwd (capture d'écran)
#     bureau   bibliothèques qu'a tout bureau (GTK 3 et ce qu'il apporte : polices, Wayland… ; son,
#              OpenGL) : un Snap classique ou une AppImage les prend sur le système, comme sur un bureau
#     snap     snapd (fabriqué depuis l'AUR sur Arch), et /snap pour les Snaps « classiques »
#     flatpak  flatpak

set -euo pipefail
. /etc/os-release
ALL=" $* "
has() { [[ "$ALL" == *" $1 "* ]]; }

retry() { for t in 1 2 3 4 5; do "$@" && return 0; echo "nouvel essai dans 20 s…"; sleep 20; done; return 1; }

PK=()
case "$ID" in
  fedora)
    has x && PK+=(xorg-x11-server-Xvfb xwininfo xwd)
    has bureau && PK+=(gtk3 alsa-lib mesa-libGL mesa-libEGL mesa-libgbm libdrm fontconfig dejavu-sans-fonts)
    has snap && PK+=(snapd)
    has flatpak && PK+=(flatpak)
    [ ${#PK[@]} = 0 ] || retry sudo dnf -y --setopt=install_weak_deps=False install "${PK[@]}" ;;
  debian | ubuntu | kali)
    has x && PK+=(xvfb x11-utils x11-apps)
    # libasound2t64 depuis Debian 13 et Ubuntu 24.04, libasound2 avant.
    has bureau && PK+=(libgl1 libegl1 libgbm1 libdrm2 fontconfig fonts-dejavu-core)
    # dbus-user-session : bus de session de l'utilisateur (présent sur un bureau, pas dans l'image « cloud »).
    has snap && PK+=(snapd dbus-user-session)
    has flatpak && PK+=(flatpak)
    retry sudo apt-get update -qq
    [ ${#PK[@]} = 0 ] || retry sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${PK[@]}"
    if has bureau; then
      for p in libasound2 libgtk-3-0; do
        retry sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${p}t64" || retry sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$p"
      done
    fi ;;
  arch)
    has x && PK+=(xorg-server-xvfb xorg-xwininfo xorg-xwd)
    has bureau && PK+=(gtk3 alsa-lib mesa libdrm fontconfig ttf-dejavu)
    has flatpak && PK+=(flatpak)
    has snap && PK+=(base-devel git go squashfs-tools)
    # Modules chargés avant la mise à jour : si elle change le noyau, ceux du noyau en cours disparaissent.
    sudo modprobe loop || true
    sudo modprobe squashfs || true
    retry sudo pacman -Sy --noconfirm --needed archlinux-keyring
    retry sudo pacman -Syu --noconfirm --needed "${PK[@]}"
    if has snap; then
      # snapd n'est pas dans les dépôts d'Arch : on le fabrique depuis l'AUR, comme un utilisateur.
      rm -rf ~/snapd && retry git clone --depth 1 https://aur.archlinux.org/snapd.git ~/snapd
      (cd ~/snapd && makepkg -si --noconfirm --nocheck)
    fi ;;
  opensuse-tumbleweed | opensuse-leap | opensuse*)
    z() { retry sudo zypper --non-interactive --gpg-auto-import-keys "$@"; }
    has x && PK+=(xorg-x11-server-Xvfb xwininfo xwd)
    has bureau && PK+=(libgtk-3-0 libasound2 libgbm1 Mesa-libGL1 Mesa-libEGL1 libdrm2 fontconfig dejavu-fonts)
    has flatpak && PK+=(flatpak)
    if has snap; then
      z addrepo --refresh "https://download.opensuse.org/repositories/system:/snappy/openSUSE_Tumbleweed" snappy
      PK+=(snapd)
    fi
    z refresh
    [ ${#PK[@]} = 0 ] || z install --no-recommends "${PK[@]}" ;;
  *) echo "distribution non prévue : $ID"; exit 2 ;;
esac

if has snap; then
  # Bus de session de l'utilisateur (snap run s'en sert).
  systemctl --user daemon-reload 2> /dev/null || true
  systemctl --user start dbus.socket 2> /dev/null || true
  # Les Snaps « classiques » demandent /snap ; certaines distributions les rangent ailleurs.
  [ -e /snap ] || sudo ln -s /var/lib/snapd/snap /snap
  sudo systemctl enable --now snapd.socket
  sudo systemctl enable --now snapd.apparmor.service 2> /dev/null || true
  sudo systemctl start snapd.service || true
  for i in $(seq 1 30); do snap version > /dev/null 2>&1 && break; sleep 5; done
  snap version
fi
has flatpak && flatpak --version
echo "Préparation terminée ($PRETTY_NAME)."

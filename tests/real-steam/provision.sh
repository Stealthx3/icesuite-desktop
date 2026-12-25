#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs inside lab-icesuite-desktop-steam (base debian13), as the lab user. Prepares the owner's real-Steam
# sitting (PLAN 1.8): an Xfce desktop that logs in by itself, Flatpak Steam from Flathub, IceBreaker from its
# own Flatpak repository, the i386 graphics libraries native Steam needs, and the "Add IceBreaker to Steam"
# launcher (add-to-steam.sh) calling the library. Nothing signs in to Steam and no licence is accepted here:
# native Steam's package (Debian's steam-installer, which asks to accept the Steam licence) and every
# sign-in are the owner's. Expects ~/icesuite-desktop/{bin/icesuite-desktop,steam/*} put there first.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
sudo sed -i 's/^Components: main.*/Components: main contrib non-free non-free-firmware/' /etc/apt/sources.list.d/debian.sources
sudo dpkg --add-architecture i386
sudo -E apt-get update -qq
sudo -E apt-get install -y -qq --no-install-recommends xfce4 xfce4-terminal lightdm dbus-x11 xserver-xorg \
  xserver-xorg-video-qxl spice-vdagent flatpak ca-certificates curl libgl1-mesa-dri:i386 libgl1:i386 \
  libglx-mesa0:i386 mesa-vulkan-drivers:i386 libc6:i386 >/dev/null
# Debian's cloud kernel has no DRM drivers, so no X server could start: boot the generic kernel instead.
sudo -E apt-get install -y -qq linux-image-amd64 >/dev/null
sudo -E apt-get purge -y -qq 'linux-image-*cloud*' >/dev/null
sudo update-grub >/dev/null 2>&1
sudo install -d /etc/lightdm/lightdm.conf.d
printf '[Seat:*]\nautologin-user=%s\nautologin-session=xfce\n' "$USER" | sudo tee /etc/lightdm/lightdm.conf.d/50-autologin.conf >/dev/null
sudo systemctl set-default graphical.target >/dev/null
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y --noninteractive flathub com.valvesoftware.Steam >/dev/null
flatpak install --user -y --noninteractive --from \
  https://stealthx3.github.io/icebreaker-client/io.github.stealthx3.icebreaker-client.flatpakref >/dev/null
d="$HOME/icesuite-desktop"
test -x "$d/bin/icesuite-desktop" && test -f "$d/steam/steam-shortcut.json"
install -m755 "$(dirname "$0")/add-to-steam.sh" "$d/add-to-steam.sh"
mkdir -p "$HOME/Desktop"
cat > "$HOME/Desktop/add-icebreaker-to-steam.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Add IceBreaker to Steam
Exec=xfce4-terminal --hold -x $d/add-to-steam.sh
Icon=$d/steam/icon-256.png
DESK
chmod +x "$HOME/Desktop/add-icebreaker-to-steam.desktop"
cp "$(dirname "$0")/SITTING.md" "$HOME/Desktop/SITTING.md"
echo "real-steam guest: ok, reboot for the desktop ($(flatpak list --user --app --columns=application | tr '\n' ' '))"

#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs once inside the lab guest (base `rust`): what the gates need beyond the Rust image.
# JDK 21 and Gradle (as icesuite-lab's Kotlin image installs them, checksum checked), cbindgen, and the
# Python `vdf` package for the parity tests. Idempotent.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
sudo sed -i 's/^Components: main.*/Components: main contrib non-free non-free-firmware/' /etc/apt/sources.list.d/debian.sources
sudo -E apt-get update -qq
sudo -E apt-get install -y -qq --no-install-recommends openjdk-21-jdk-headless g++ python3-vdf unzip >/dev/null
# P2's nested-Gamescope check: gamescope (contrib) with lavapipe needs a DRM render node, which Debian's cloud
# kernel lacks, so the guest boots the generic kernel (reboot once after the first run).
sudo -E apt-get install -y -qq --no-install-recommends gamescope xwayland x11-utils x11-apps mesa-vulkan-drivers \
  linux-image-amd64 >/dev/null
if dpkg -l 'linux-image-*cloud*' 2>/dev/null | grep -q '^ii'; then
  sudo -E apt-get purge -y -qq 'linux-image-*cloud*' >/dev/null; sudo update-grub >/dev/null 2>&1
  echo "provision: generic kernel installed; reboot the guest"
fi
GRADLE_VER="${GRADLE_VER:-8.14.3}"
if [ ! -x "/opt/gradle-$GRADLE_VER/bin/gradle" ]; then
  t="$(mktemp -d)"; curl -fsSLo "$t/g.zip" "https://services.gradle.org/distributions/gradle-$GRADLE_VER-bin.zip"
  curl -fsSLo "$t/g.sha256" "https://services.gradle.org/distributions/gradle-$GRADLE_VER-bin.zip.sha256"
  echo "$(cat "$t/g.sha256")  $t/g.zip" | sha256sum -c --quiet
  sudo unzip -q "$t/g.zip" -d /opt; sudo ln -sf "/opt/gradle-$GRADLE_VER/bin/gradle" /usr/local/bin/gradle; rm -rf "$t"
fi
. "$HOME/.cargo/env"
command -v cbindgen >/dev/null || cargo install cbindgen --locked --version 0.29.2 >/dev/null
echo "provision: ok ($(java -version 2>&1 | head -1); gradle $GRADLE_VER; $(cbindgen --version))"

#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs once inside the lab guest (base `rust`): what the gates need beyond the Rust image.
# JDK 21 and Gradle (as icesuite-lab's Kotlin image installs them, checksum checked), cbindgen, and the
# Python `vdf` package for the parity tests. Idempotent.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
sudo -E apt-get update -qq
sudo -E apt-get install -y -qq --no-install-recommends openjdk-21-jdk-headless g++ python3-vdf unzip >/dev/null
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

#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# P2 gate, window tagging: a window open before tagging starts stays untagged, and windows that appear during a
# launch get the app's STEAM_GAME.
#   tag-test.sh gamescope   inside a nested Gamescope (headless backend). Needs a Vulkan device with
#                           VK_EXT_physical_device_drm: not the software driver of Debian 13's guests.
#   tag-test.sh xvfb        on Xvfb with Game Mode's environment (XDG_CURRENT_DESKTOP=gamescope): the same X11
#                           logic against a real X server, without Gamescope itself.
set -euo pipefail
server="${1:-gamescope}"
cd "$(dirname "$0")/../.."
. "$HOME/.cargo/env" 2>/dev/null || true
if [ "$server" = gamescope ]; then
  command -v gamescope >/dev/null || { echo "tag-test: run scripts/provision.sh first (gamescope, generic kernel)"; exit 1; }
  [ -e /dev/dri/renderD128 ] || { echo "tag-test: no DRM render node (cloud kernel?); see scripts/provision.sh"; exit 1; }
else
  command -v Xvfb >/dev/null || sudo -E DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends xvfb >/dev/null
fi
cargo build --release --locked -q -p icesuite-desktop-cli
bin="$PWD/target/release/icesuite-desktop"
out="$PWD/target/gamescope"; mkdir -p "$out"; rm -f "$out"/*
APP_ID=4231199437
inner() {
  set -u
  export SteamAppId=$APP_ID
  echo "env: DISPLAY=$DISPLAY GAMESCOPE_WAYLAND_DISPLAY=${GAMESCOPE_WAYLAND_DISPLAY:-} XDG_CURRENT_DESKTOP=${XDG_CURRENT_DESKTOP:-}"
  "$bin" session
  xclock -name before & sleep 2                      # open before tagging: must stay untagged
  "$bin" windows-tag --seconds 6 > "$out/tagger.txt" & tagger=$!
  sleep 1
  "$bin" launch '{"argv": ["sh", "-c", "xeyes -name launched1 & xclock -name launched2 & sleep 4; kill %1 %2"]}' > "$out/launch.txt" &
  sleep 3
  for w in $(xwininfo -root -children | awk '/^ +0x/{print $1}'); do
    printf '%s %s %s\n' "$w" "$(xprop -id "$w" WM_CLASS 2>/dev/null | sed 's/.*= //')" "$(xprop -id "$w" STEAM_GAME 2>/dev/null | sed 's/.*= //')"
  done > "$out/windows.txt"
  wait "$tagger"
  kill %1 2>/dev/null || true
}
export -f inner; export bin out APP_ID
if [ "$server" = gamescope ]; then
  timeout 60 gamescope --backend headless -W 1280 -H 720 -- bash -c inner 2>"$out/gamescope.log" | tee "$out/inner.txt"
else
  Xvfb :77 -screen 0 1280x720x24 2>"$out/xvfb.log" & xvfb=$!; sleep 1
  DISPLAY=:77 XDG_CURRENT_DESKTOP=gamescope timeout 60 bash -c inner | tee "$out/inner.txt"
  kill "$xvfb"
fi
echo "--- windows (id, class, STEAM_GAME)"; cat "$out/windows.txt"; cat "$out/tagger.txt"
before="$(grep '"before"' "$out/windows.txt" || true)"
launched="$(grep -E '"launched[12]"' "$out/windows.txt" || true)"
ok=1
[ -n "$launched" ] || { echo "FAIL: no launched windows seen"; ok=0; }
grep -E '"launched[12]"' "$out/windows.txt" | grep -qv " $APP_ID\$" && { echo "FAIL: a launched window lacks STEAM_GAME=$APP_ID"; ok=0; }
[ -n "$before" ] && grep -q " $APP_ID\$" <<<"$before" && { echo "FAIL: the window open before tagging was tagged"; ok=0; }
[ "$ok" = 1 ] && echo "tag-test ($server): PASS" || { echo "tag-test ($server): FAIL"; exit 1; }

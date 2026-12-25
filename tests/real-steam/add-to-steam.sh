#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# "Add IceBreaker to Steam", as an app does it through the library: status, the quit-Steam-first question,
# then add with the user's answer. Run from the guest's desktop launcher.
set -uo pipefail
d="$HOME/icesuite-desktop"
opts="{\"app_id\": \"io.github.stealthx3.icebreaker-client\", \"steam_config\": \"$d/steam/steam-shortcut.json\"}"
isd() { "$d/bin/icesuite-desktop" app-steam "$@" --options "$opts"; }
echo "== Steam as the library sees it"
st="$(isd status)"; echo "$st"
if ! grep -q '"steam": true' <<<"$st"; then echo; echo "Steam not found: start Steam once and sign in, then quit it and try again."; exit 1; fi
if grep -q '"user"' <<<"$st"; then :; else echo; echo "No Steam account yet: sign in to Steam once, quit it, then try again."; exit 1; fi
cmd="$(sed -n 's/.*"flatpak_steam_command": "\(.*\)".*/\1/p' <<<"$st")"
if [ -n "$cmd" ]; then echo; echo "Steam (Flatpak) needs permission to start other Flatpak apps. Run this once, yourself:"; echo "  $cmd"; fi
echo
read -r -p "Have you quit Steam completely, including its tray icon? [y/N] " ok
case "$ok" in y|Y|yes) closed=--steam-closed ;; *) closed= ;; esac
echo "== Add"
isd add $closed
echo
echo "Start Steam to see IceBreaker in your library (collection: IceSuite)."

#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Writes a sample app's five Steam images (solid-colour PNGs at Steam's sizes) and its steam-shortcut.json.

usage: python3 -I samples/art/make-art.py OUT_DIR APP_ID NAME RRGGBB
"""
import json, os, struct, sys, zlib

SIZES = {'capsule': ('capsule-600x900.png', 600, 900), 'header': ('header-920x430.png', 920, 430),
         'hero': ('hero-3840x1240.png', 3840, 1240), 'logo': ('logo-1280x720.png', 1280, 720),
         'icon': ('icon-256.png', 256, 256)}


def png(w, h, rgb):
    row = b'\x00' + bytes(rgb) * w
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(row * h, 9)) + chunk(b'IEND', b''))


def main(out, app_id, name, colour):
    os.makedirs(out, exist_ok=True)
    rgb = bytes.fromhex(colour)
    for f, w, h in SIZES.values():
        open(os.path.join(out, f), 'wb').write(png(w, h, rgb))
    cfg = {'app_id': app_id, 'name': name, 'launch_args': '', 'tags': ['IceSuite'],
           'art': {k: v[0] for k, v in SIZES.items()}}
    open(os.path.join(out, 'steam-shortcut.json'), 'w').write(json.dumps(cfg, indent=2) + '\n')


if __name__ == '__main__':
    main(*sys.argv[1:5])

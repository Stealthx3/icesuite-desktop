#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Drives the two sample apps' --steam mode on a fake Steam (native, account 12345, another game already in it) and
checks every write with the `vdf` package, independent of the library."""
import argparse, json, os, shutil, subprocess, sys
import vdf

OTHER = {'appid': -1234567890, 'AppName': 'Another Game', 'Exe': '"/usr/bin/another-game"', 'StartDir': '"/usr/bin/"',
         'icon': '', 'ShortcutPath': '', 'LaunchOptions': '', 'IsHidden': 0, 'AllowDesktopConfig': 1, 'AllowOverlay': 1,
         'OpenVR': 0, 'Devkit': 0, 'DevkitGameID': '', 'DevkitOverrideAppID': 0, 'LastPlayTime': 1763700000,
         'FlatpakAppID': '', 'tags': {'0': 'Favorites'}}
GRID = {'capsule': '{id}p.png', 'header': '{id}.png', 'hero': '{id}_hero.png', 'logo': '{id}_logo.png', 'icon': '{id}_icon.png'}
results = []


def check(ok, what):
    print(('PASS ' if ok else 'FAIL ') + what)
    results.append(ok)


def main():
    ap = argparse.ArgumentParser()
    for k in ('qt', 'qt-steam', 'compose', 'compose-steam', 'lib', 'work'):
        ap.add_argument('--' + k, required=True)
    a = ap.parse_args()
    shutil.rmtree(a.work, ignore_errors=True)
    home = os.path.join(a.work, 'home')
    cfgdir = os.path.join(home, '.local/share/Steam/userdata/12345/config')
    os.makedirs(cfgdir)
    vdfp = os.path.join(cfgdir, 'shortcuts.vdf')
    open(vdfp, 'wb').write(vdf.binary_dumps({'shortcuts': {'0': OTHER}}))
    base_env = {k: v for k, v in os.environ.items() if k not in ('FLATPAK_ID', 'ICESUITE_DESKTOP_STEAM_ROOT')}
    base_env.update(HOME=home, LD_LIBRARY_PATH=a.lib, JDK_JAVA_OPTIONS=f'-Djna.library.path={a.lib}', QT_QPA_PLATFORM='offscreen')
    apps = [('Qt', a.qt, a.qt_steam), ('Compose', a.compose, a.compose_steam)]

    def run(exe, steam, *args):
        env = dict(base_env, ICESUITE_HELLO_STEAM_DIR=steam)
        p = subprocess.run([exe, '--steam', *args], capture_output=True, text=True, env=env, timeout=120)
        line = [l for l in p.stdout.splitlines() if l.startswith('{')]
        return p.returncode, json.loads(line[-1]) if line else {}, p.stderr

    for name, exe, steam in apps:
        cfg = json.load(open(os.path.join(steam, 'steam-shortcut.json')))
        code, st, _ = run(exe, steam, 'status')
        check(code == 0 and st.get('steam') is True and st.get('added') is False and st.get('offer') is True,
              f'{name}: status finds Steam and makes the first-run offer')
        before = open(vdfp, 'rb').read()
        code, r, err = run(exe, steam, 'add')
        check(code == 0 and r.get('outcome') == 'steam_may_be_running' and open(vdfp, 'rb').read() == before
              and 'Quit Steam completely first' in err, f'{name}: add without confirmation writes nothing and asks to quit Steam')
        code, r, _ = run(exe, steam, 'add', '--steam-closed')
        check(code == 0 and r.get('outcome') == 'done', f'{name}: add with Steam closed')
        sc = vdf.binary_loads(open(vdfp, 'rb').read())['shortcuts']
        ours = [e for e in sc.values() if e.get('FlatpakAppID') == cfg['app_id']]
        check(len(ours) == 1, f'{name}: one shortcut for {cfg["app_id"]}')
        e = ours[0] if ours else {}
        check(e.get('AppName') == cfg['name'] and e.get('Exe') == '"/usr/bin/flatpak"'
              and e.get('LaunchOptions') == f'run {cfg["app_id"]}' and list(e.get('tags', {}).values()) == ['IceSuite'],
              f'{name}: name, launch and the IceSuite collection')
        sid = e.get('appid', 0) & 0xffffffff
        grid = os.path.join(cfgdir, 'grid')
        same = all(open(os.path.join(grid, GRID[k].format(id=sid)), 'rb').read() == open(os.path.join(steam, f), 'rb').read()
                   for k, f in cfg['art'].items() if os.path.exists(os.path.join(grid, GRID[k].format(id=sid))))
        check(all(os.path.exists(os.path.join(grid, GRID[k].format(id=sid))) for k in cfg['art']) and same,
              f'{name}: the five images, byte for byte')
        check(dict(sc['0']) == OTHER, f'{name}: the other game unchanged')
        code, st, _ = run(exe, steam, 'status')
        check(st.get('added') is True and st.get('offer') is False and st.get('art_update') is False,
              f'{name}: status shows it added, no offer, no new art')
        open(os.path.join(steam, 'logo-1280x720.png'), 'ab').write(b'new export')
        code, st, _ = run(exe, steam, 'status')
        check(st.get('art_update') is True, f'{name}: new art reported, not copied')
        code, r, _ = run(exe, steam, 'refresh')
        code, st, _ = run(exe, steam, 'status')
        check(r.get('outcome') == 'done' and st.get('art_update') is False, f'{name}: refresh on request copies it')

    for name, exe, steam in apps:
        code, r, _ = run(exe, steam, 'remove', '--steam-closed')
        check(code == 0 and r.get('outcome') == 'done', f'{name}: remove with Steam closed')
    sc = vdf.binary_loads(open(vdfp, 'rb').read())['shortcuts']
    check(list(sc) == ['0'] and dict(sc['0']) == OTHER, 'both removed: only the other game is left')
    print(f'\nsamples: {sum(results)}/{len(results)} checks; ' + ('PASS' if all(results) else 'FAIL'))
    return 0 if all(results) else 1


if __name__ == '__main__':
    sys.exit(main())

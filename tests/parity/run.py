#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""P1 parity gate: the port writes what the Python helper writes, byte for byte.

Every case in both apps' helper tests (IceBreaker's scripts/desktop/check/steam-shortcut-test.py and IceFin
Player's tests/icefin/steam/test_steam_shortcut.py), plus edge cases the helper's code handles, is run as a
sequence of steps twice, at the same absolute path: once with the reference helper (reference/add_to_steam.py,
the ai-assets master, identical in both apps) and once with the port (`icesuite-desktop steam ...`). After
every step the whole fake home is snapshotted: every file's bytes, every folder, every link. The two runs
must agree on the snapshots, the exit codes and stdout. stderr is shown on a mismatch but not compared
(Python's own exception texts are not part of the contract).

usage: python3 -I tests/parity/run.py [--port CMD] [--case NAME] [-v]
  --port   the port's command (default: target/release/icesuite-desktop, built if missing)
"""
import argparse, json, os, shutil, struct, subprocess, sys, tempfile, zlib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
HELPER = os.path.join(HERE, 'reference', 'add_to_steam.py')
FLATPAK_STEAM = 'com.valvesoftware.Steam'

# ------------------------------------------------------------------ fixtures

def png(w, h, extra=b''):
    """A small valid PNG header with the given size (the helper copies bytes; content doesn't matter)."""
    ihdr = struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IEND', b'') + extra

ART = {'capsule': ('capsule-600x900.png', 600, 900), 'header': ('header-920x430.png', 920, 430),
       'hero': ('hero-3840x1240.png', 3840, 1240), 'logo': ('logo-1280x720.png', 1280, 720),
       'icon': ('icon-256.png', 256, 256)}

APPS = {  # the two apps' configs as shipped
    'icebreaker': {'app_id': 'io.github.stealthx3.icebreaker-client', 'name': 'IceBreaker', 'launch_args': '',
                   'tags': ['IceSuite']},
    'icefin': {'app_id': 'io.github.stealthx3.icefinplayer', 'name': 'IceFin Player', 'launch_args': '--fullscreen',
               'tags': ['IceSuite']},
}


def write_pkg(d, app, art=None, **over):
    """A packaging/steam folder: config plus art. `art` maps key -> extra bytes (None: all five, plain)."""
    os.makedirs(d, exist_ok=True)
    cfg = dict(APPS[app], **over)
    keys = list(ART) if art is None else list(art)
    cfg.setdefault('art', {k: ART[k][0] for k in keys})
    for k in keys:
        f, w, h = ART[k]
        open(os.path.join(d, f), 'wb').write(png(w, h, (art or {}).get(k) or b''))
    path = os.path.join(d, 'steam-shortcut.json')
    open(path, 'w').write(json.dumps(cfg, indent=2))
    return path


def vdf_map(d):
    """Binary VDF writer, independent of the helper (as IceBreaker's test has it, plus 0x07 for tuples)."""
    out = b''
    for k, v in d.items():
        kb = k.encode('utf-8', 'surrogateescape') + b'\0'
        if isinstance(v, dict):
            out += b'\x00' + kb + vdf_map(v)
        elif isinstance(v, tuple) and v[0] == 'u64':
            out += b'\x07' + kb + struct.pack('<Q', v[1])
        elif isinstance(v, int):
            out += b'\x02' + kb + struct.pack('<i', v)
        elif isinstance(v, bytes):
            out += b'\x01' + kb + v + b'\0'
        else:
            out += b'\x01' + kb + v.encode() + b'\0'
    return out + b'\x08'


def steam_root(home, kind='native', users=('12345',)):
    rel = {'native': '.local/share/Steam', 'flatpak': f'.var/app/{FLATPAK_STEAM}/data/Steam',
           'flatpak-new': f'.var/app/{FLATPAK_STEAM}/.local/share/Steam', 'plain': 'Steam'}[kind]
    root = os.path.join(home, rel)
    for u in users:
        os.makedirs(os.path.join(root, 'userdata', u, 'config'), exist_ok=True)
    os.makedirs(os.path.join(root, 'userdata', '0'), exist_ok=True)  # Steam's anonymous folder
    return root


def shortcuts(root, user, entries, raw=None):
    c = os.path.join(root, 'userdata', user, 'config')
    os.makedirs(c, exist_ok=True)
    open(os.path.join(c, 'shortcuts.vdf'), 'wb').write(raw if raw is not None else vdf_map({'shortcuts': entries}))


OTHER_IB = {'appid': -1234567, 'AppName': 'Other Game', 'Exe': '"/usr/bin/other"', 'StartDir': '"/usr/bin/"',
            'LastPlayTime': 1700000000, 'tags': {'0': 'Favorites'}}
OTHER_IF = {'appid': -1234567890, 'AppName': 'Another Game', 'Exe': '"/usr/bin/another-game"',
            'StartDir': '"/usr/bin/"', 'icon': '', 'ShortcutPath': '', 'LaunchOptions': '--their-flag', 'IsHidden': 0,
            'AllowDesktopConfig': 1, 'AllowOverlay': 1, 'OpenVR': 0, 'Devkit': 0, 'DevkitGameID': '',
            'DevkitOverrideAppID': 0, 'LastPlayTime': 1763700000, 'FlatpakAppID': '',
            'tags': {'0': 'Favorites', '1': 'Retro'}}


def sid(exe, name):
    return (zlib.crc32((exe + name).encode()) & 0xffffffff) | 0x80000000


# ------------------------------------------------------------------ cases
# Each case: setup(base) -> context dict; then steps: (args, env_extra) or a callable(base, ctx) that changes
# files between steps (as the apps' tests do: the user edits tags, an update brings new art).

def S(*args, env=None, cfg='cfg'):
    return ('run', list(args), env or {}, cfg)


def F(fn):
    return ('fs', fn)


CASES = {}


def case(name):
    def deco(fn):
        CASES[name] = fn
        return fn
    return deco


# --- IceFin Player's test, case by case

@case('icefin/empty-account')
def _(b):
    root = steam_root(b['home'], 'plain')
    b['cfg'] = write_pkg(b['pkg'], 'icefin')
    return [S('add', '--steam-root', root, '--yes'), S('status', '--steam-root', root)]


@case('icefin/existing-two-accounts')
def _(b):
    root = steam_root(b['home'], 'plain', users=('12345', '67890'))
    for u in ('12345', '67890'):
        shortcuts(root, u, {'0': OTHER_IF})
        g = os.path.join(root, 'userdata', u, 'config', 'grid')
        os.makedirs(g)
        open(os.path.join(g, f"{OTHER_IF['appid'] & 0xffffffff}p.png"), 'wb').write(b'their art')
    b['cfg'] = write_pkg(b['pkg'], 'icefin')
    b['cfg2'] = write_pkg(b['pkg2'], 'icefin', art={'capsule': b'', 'header': b'', 'hero': b'', 'logo': b'new export',
                                                    'icon': b''})

    def user_tags(bb):  # the user puts IceFin in a collection of their own (written with the independent writer)
        import importlib.util
        spec = importlib.util.spec_from_file_location('h', HELPER)
        h = importlib.util.module_from_spec(spec); spec.loader.exec_module(h)
        p = os.path.join(root, 'userdata', '12345', 'config', 'shortcuts.vdf')
        d = h.vdf_load(open(p, 'rb').read())
        d['shortcuts']['1']['tags'] = {'0': 'IceSuite', '1': 'Couch'}
        open(p, 'wb').write(vdf_map(d))
    return [S('add', '--steam-root', root, '--yes'), S('add', '--steam-root', root, '--yes'), F(user_tags),
            S('refresh', '--steam-root', root, cfg='cfg2'), S('add', '--steam-root', root, '--yes'),
            S('remove', '--steam-root', root, '--yes'), S('refresh', '--steam-root', root)]


@case('icefin/flatpak-steam')
def _(b):
    root = steam_root(b['home'], 'flatpak')
    b['cfg'] = write_pkg(b['pkg'], 'icefin')
    return [S('add', '--steam-root', root, '--yes'), S('status', '--steam-root', root),
            S('remove', '--steam-root', root, '--yes')]


@case('icefin/sandbox-without-yes')
def _(b):
    root = steam_root(b['home'], 'plain')
    b['cfg'] = write_pkg(b['pkg'], 'icefin')
    return [S('add', '--steam-root', root, env={'FLATPAK_ID': APPS['icefin']['app_id']}),
            S('remove', '--steam-root', root, env={'FLATPAK_ID': APPS['icefin']['app_id']})]


@case('icefin/no-steam-then-discovery')
def _(b):
    b['cfg'] = write_pkg(b['pkg'], 'icefin')
    return [S('status'), S('add', '--yes'), F(lambda bb: steam_root(b['home'], 'native')), S('status'),
            S('add', '--yes')]


# --- IceBreaker's test

@case('icebreaker/full-cycle')
def _(b):
    root = steam_root(b['home'], 'plain')
    shortcuts(root, '12345', {'0': OTHER_IB})
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    hero = lambda bb: os.remove(os.path.join(root, 'userdata', '12345', 'config', 'grid',
                                             f"{sid(chr(34) + '/usr/bin/flatpak' + chr(34), 'IceBreaker')}_hero.png"))
    return [S('add', '--steam-root', root), S('add', '--steam-root', root, '--yes'),
            S('add', '--steam-root', root, '--yes'), F(hero), S('refresh', '--steam-root', root),
            S('status', '--steam-root', root), S('remove', '--steam-root', root, '--yes')]


# --- edge cases the helper's code handles

@case('edge/discovery-every-layout-and-symlink')
def _(b):
    h = b['home']
    native = steam_root(h, 'native', users=('111', '222'))
    os.makedirs(os.path.join(h, '.steam'))
    os.symlink(native, os.path.join(h, '.steam', 'steam'))  # the usual symlink: merged, listed once
    steam_root(h, 'flatpak', users=('333',))
    steam_root(h, 'flatpak-new', users=('444',))
    os.makedirs(os.path.join(native, 'userdata', 'notanumber'))
    open(os.path.join(native, 'userdata', '555'), 'w').write('a file, not an account')
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    return [S('status'), S('add', '--yes'), S('add', '--yes', '--user', '111'), S('refresh'),
            S('remove', '--yes', '--user', '333'), S('remove', '--yes')]


@case('edge/steam-running-pidfile')
def _(b):
    root = steam_root(b['home'], 'native')
    os.makedirs(os.path.join(b['home'], '.steam'))
    open(os.path.join(b['home'], '.steam', 'steam.pid'), 'w').write(f'{os.getpid()}\n')
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    stale = lambda bb: open(os.path.join(b['home'], '.steam', 'steam.pid'), 'w').write('999999999')
    junk = lambda bb: open(os.path.join(b['home'], '.steam', 'steam.pid'), 'w').write('not a pid')
    return [S('add'), S('remove'), S('refresh', '--steam-root', root), F(stale), S('add', '--steam-root', root),
            F(junk), S('remove', '--steam-root', root)]


@case('edge/lowercase-keys-from-older-steam')
def _(b):
    root = steam_root(b['home'], 'plain')
    exe = '"/usr/bin/flatpak"'
    old = {'appid': sid(exe, 'IceBreaker') - (1 << 32), 'appname': 'icebreaker old', 'exe': exe,
           'startdir': '"/old/"', 'icon': '/old/icon.png', 'LaunchOptions': 'old', 'IsHidden': 1,
           'LastPlayTime': 1750000000, 'tags': {'0': 'Mine'}}
    shortcuts(root, '12345', {'0': OTHER_IB, '1': old})
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    return [S('status', '--steam-root', root), S('add', '--steam-root', root, '--yes'),
            S('remove', '--steam-root', root, '--yes')]


@case('edge/found-by-flatpakappid-keeps-its-id')
def _(b):
    root = steam_root(b['home'], 'plain')
    ours = {'AppID': -5, 'AppName': 'Renamed', 'Exe': '"/x"', 'flatpakappid': APPS['icefin']['app_id'],
            'tags': {'0': 'A', '2': 'B'}}  # a gap in tag numbering: the helper reuses "2"
    shortcuts(root, '12345', {'0': ours, '1': OTHER_IF})
    b['cfg'] = write_pkg(b['pkg'], 'icefin', tags=['IceSuite', 'B', 'Media'])
    return [S('add', '--steam-root', root, '--yes'), S('refresh', '--steam-root', root),
            S('remove', '--steam-root', root, '--yes')]


@case('edge/non-contiguous-entry-keys')
def _(b):
    root = steam_root(b['home'], 'plain')
    shortcuts(root, '12345', {'0': OTHER_IB, '5': dict(OTHER_IF), '1': {'AppName': 'third', 'appid': 7}})
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    return [S('add', '--steam-root', root, '--yes'), S('remove', '--steam-root', root, '--yes')]


@case('edge/uint64-and-bad-utf8')
def _(b):
    root = steam_root(b['home'], 'plain')
    weird = dict(OTHER_IB, Exe=b'"/usr/bin/\xff\xfeodd"', Big=('u64', 123), AppName='Caf\u00e9 \U0001F600')
    shortcuts(root, '12345', {'0': weird})
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker', name='Ice\u00e9 Breaker \U0001F600')
    return [S('add', '--steam-root', root, '--yes'), S('status', '--steam-root', root),
            S('remove', '--steam-root', root, '--yes')]


@case('edge/empty-and-odd-files')
def _(b):
    root = steam_root(b['home'], 'plain', users=('1', '2', '3'))
    shortcuts(root, '1', None, raw=b'')                        # empty file
    shortcuts(root, '2', None, raw=vdf_map({'other': {}}))    # no "shortcuts" map
    shortcuts(root, '3', None, raw=vdf_map({'shortcuts': {}}) + b'\x08')  # Steam's trailing end byte
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    return [S('status', '--steam-root', root), S('add', '--steam-root', root, '--yes'),
            S('remove', '--steam-root', root, '--yes')]


@case('edge/launch-args-and-partial-art')
def _(b):
    root = steam_root(b['home'], 'flatpak-new')
    b['cfg'] = write_pkg(b['pkg'], 'icefin', art={'capsule': b'', 'hero': b''}, launch_args='  --a  b \t\n',
                         tags=[])
    return [S('add', '--steam-root', root, '--yes'), S('refresh', '--steam-root', root),
            S('remove', '--steam-root', root, '--yes')]


@case('edge/user-flag-for-missing-account')
def _(b):
    root = steam_root(b['home'], 'plain')
    b['cfg'] = write_pkg(b['pkg'], 'icebreaker')
    return [S('status', '--steam-root', root, '--user', '98765'), S('add', '--steam-root', root, '--yes', '--user', '98765'),
            S('remove', '--steam-root', root, '--yes', '--user', '98765')]


@case('edge/config-errors')
def _(b):
    root = steam_root(b['home'], 'plain')
    d = b['pkg']
    good = write_pkg(d, 'icebreaker')
    bad = {}
    for name, text in {'no-name': json.dumps({'app_id': 'a.b.c'}), 'not-json': '{', 'empty-name': json.dumps(
            {'app_id': 'a.b.c', 'name': ''}), 'bad-art-key': json.dumps({'app_id': 'a.b.c', 'name': 'n', 'art': {'banner': 'x.png'}}),
            'missing-art': json.dumps({'app_id': 'a.b.c', 'name': 'n', 'art': {'hero': 'missing.png'}})}.items():
        p = os.path.join(d, f'{name}.json')
        open(p, 'w').write(text)
        bad[name] = p
    b.update({f'cfg:{k}': v for k, v in bad.items()}, cfg=good)
    steps = [S('add', '--steam-root', root, '--yes', cfg=f'cfg:{k}') for k in bad]
    return steps + [S('status', '--config-missing', cfg='none'), S('status', '--steam-root', root, cfg='nofile')]


# ------------------------------------------------------------------ running

def snapshot(top):
    out = {}
    for dirpath, dirnames, filenames in os.walk(top):
        rel = os.path.relpath(dirpath, top)
        for d in sorted(dirnames):
            p = os.path.join(dirpath, d)
            out[os.path.join(rel, d)] = ('link', os.readlink(p)) if os.path.islink(p) else ('dir',)
        for f in sorted(filenames):
            p = os.path.join(dirpath, f)
            out[os.path.join(rel, f)] = ('link', os.readlink(p)) if os.path.islink(p) else ('file', open(p, 'rb').read())
    return out


def run_case(name, impl, base):
    shutil.rmtree(base, ignore_errors=True)
    b = {'home': os.path.join(base, 'home'), 'pkg': os.path.join(base, 'pkg'), 'pkg2': os.path.join(base, 'pkg2')}
    os.makedirs(b['home'])
    steps = CASES[name](b)
    results = []
    for st in steps:
        if st[0] == 'fs':
            st[1](b)
            results.append(('fs', snapshot(base)))
            continue
        _, args, env_extra, cfgkey = st
        env = {k: v for k, v in os.environ.items() if k not in ('FLATPAK_ID', 'ICESUITE_DESKTOP_STEAM_ROOT',
                                                                'ICESUITE_DESKTOP_FLATPAK_INFO')}
        env.update(HOME=b['home'], **env_extra)
        args = list(args)
        if cfgkey == 'none':
            args = [a for a in args if a != '--config-missing']
        else:
            args += ['--config', b.get(cfgkey, os.path.join(base, 'nonexistent.json'))]
        p = subprocess.run(impl + args, capture_output=True, env=env, cwd=base)
        results.append((args, p.returncode, p.stdout, p.stderr, snapshot(base)))
    return results


def diff_snap(a, b):
    lines = []
    for k in sorted(set(a) | set(b)):
        if a.get(k) != b.get(k):
            show = lambda v: 'absent' if v is None else (v[0] if v[0] != 'file' else f'file {len(v[1])} bytes')
            lines.append(f'      {k}: helper {show(a.get(k))}, port {show(b.get(k))}')
    return lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--port')
    ap.add_argument('--case', action='append')
    ap.add_argument('-v', action='store_true')
    a = ap.parse_args()
    port = a.port.split() if a.port else None
    if port is None:
        exe = os.path.join(REPO, 'target', 'release', 'icesuite-desktop')
        subprocess.run(['cargo', 'build', '--release', '--locked', '-q', '-p', 'icesuite-desktop-cli'], cwd=REPO, check=True)
        port = [exe, 'steam']
    helper = [sys.executable, '-I', HELPER]
    names = a.case or list(CASES)
    tmp = tempfile.mkdtemp(prefix='isd-parity-')
    failed, steps_total = [], 0
    try:
        for name in names:
            base = os.path.join(tmp, 'case')
            ra = run_case(name, helper, base)
            rb = run_case(name, port, base)
            bad = []
            for i, (x, y) in enumerate(zip(ra, rb)):
                steps_total += 1
                if x[0] == 'fs':
                    if x[1] != y[1]:
                        bad.append(f'  step {i + 1} (file change): trees differ before the next step')
                    continue
                args, ca, oa, ea, sa = x
                _, cb, ob, eb, sb = y
                what = ' '.join(args[:-2] if '--config' in args else args).replace(tmp, '$T')
                if ca != cb:
                    bad.append(f'  step {i + 1} `{what}`: exit helper {ca}, port {cb}')
                if oa != ob:
                    bad.append(f'  step {i + 1} `{what}`: stdout differs\n    helper: {oa!r}\n    port:   {ob!r}')
                d = diff_snap(sa, sb)
                if d:
                    bad.append(f'  step {i + 1} `{what}`: files differ\n' + '\n'.join(d))
                if bad and bad[-1].startswith(f'  step {i + 1}') and ea != eb:
                    bad.append(f'    stderr helper: {ea!r}\n    stderr port:   {eb!r}')
                if a.v:
                    print(f'  {name} step {i + 1} `{what}`: exit {ca}')
            if len(ra) != len(rb):
                bad.append('  step counts differ')
            print(('PASS ' if not bad else 'FAIL ') + f'{name} ({len(ra)} steps)')
            for line in bad:
                print(line)
            if bad:
                failed.append(name)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print(f'\nparity: {len(names) - len(failed)}/{len(names)} cases, {steps_total} steps; '
          + ('PASS' if not failed else 'FAIL: ' + ', '.join(failed)))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())

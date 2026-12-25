# Sample apps

The smallest Qt and Compose apps, adding themselves to Steam through icesuite-desktop (PLAN 4.3). They
start from icesuite-release's Windows-pipeline samples (`samples/windows-qt`, `samples/windows-compose`,
MIT, at ba0c6a1). Each one gains a `--steam` mode that makes the library's calls as a real app would:
the first-run offer, the quit-Steam-first confirmation, add, art refresh and remove.

```sh
IceSuiteHelloQt --steam status                 # the library's status JSON (offer, added, art_update…)
IceSuiteHelloQt --steam add                    # refused: Steam may be running (no confirmation)
IceSuiteHelloQt --steam add --steam-closed     # the user confirmed Steam is closed
IceSuiteHelloQt --steam refresh | remove [--steam-closed] | decline
```

Each one finds its Steam art in `steam/` next to the executable (or `$ICESUITE_HELLO_STEAM_DIR`), made by
`samples/art/make-art.py`. `tests/samples/run.sh` builds both in the lab and checks what they write with
an independent VDF reader.

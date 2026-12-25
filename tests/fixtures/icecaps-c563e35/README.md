# IceCaps combined fixtures (vendored)

`deck/`, `desk/` and `living-room/` (each `audio/`, `display/`, `input/`) and their `*.expected.json` are copied
unchanged from IceCaps at commit c563e35 (`tests/fixtures/scenarios/` and `tests/scenarios/`; full hash in
`.icecaps-pin`), with `git archive`. LGPL-2.1-or-later, like IceCaps. The IceCaps binding's tests
(`bindings/kotlin/src/test/.../caps/`) probe them through libicecaps built from that same commit
(`tests/icecaps/build-libicecaps.sh`). Refresh only by copying a newer IceCaps commit whole, and record it.

## PII scanner allowlist

`.pii-redaction.json` allows these exact strings (JSON has no comments, so the reasons are here). They match the
scanner's patterns but identify nobody; IceCaps' own `.pii-redaction.json` allows the same:

- `t@args.AGC` … `t@args.SUBDEV`: ALSA configuration argument tokens in the captured `alsa.json`, which the email
  pattern catches.
- `alsa-devel@alsa-project.org`: the ALSA project's public mailing list, in ALSA's configuration files.
- `0003:054C:0CE6`: the bus, vendor and product IDs of a Sony DualSense in a sysfs path, which the IPv6 pattern
  catches. The pad's MAC in the same file is already the documentation placeholder `00:00:5E:00:53:00`.

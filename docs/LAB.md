# Lab

Every build and test of icesuite-desktop runs in a libvirt guest (VM Lab Standard v1.4), watchable in
Virtual Machine Manager. Configuration: `lab.env` (base `rust`: icesuite-lab's Rust image,
`icesuite-img-rust-*` in the `VMDisks` pool; guest `lab-icesuite-desktop-main`).

## Use

```sh
LAB_MAX_GUESTS_IGNORE='lab-ti-* lab-jobs-* lab-tick-tock-*' scripts/lab.sh up     # create or start the guest
scripts/lab.sh push                                    # copy the working tree to /home/lab/src
scripts/lab.sh run 'bash scripts/provision.sh'         # once: JDK, Kotlin compiler, C++ compiler, Python vdf
scripts/lab.sh run 'bash scripts/gate.sh'              # fmt, clippy, tests, header, ABI programs
scripts/lab.sh down
```

Before `up`: count running IceSuite guests on both URIs (at most 3; `lab-ti-*`, `lab-jobs-*`,
`lab-tick-tock-*` don't count) and check `free -g` shows at least 16 GB available.

## Log

- 2026-12-25: guest `lab-icesuite-desktop-main` created from base `rust` (20 GB overlay in `VMDisks`), provisioned
  with `scripts/provision.sh`; P0 gate passed. The desktop's SSH agent refuses to sign, so lab commands run
  with `SSH_AUTH_SOCK=` (the key file is used directly).
- 2026-12-25: P1 build, parity run (16/16) and gate in the guest (slot from the coordinating session); shut down after.
- 2026-12-25: `scripts/provision.sh` now enables contrib and installs Gamescope, x11 tools and the generic
  kernel (the cloud kernel has no DRM); the main guest boots the generic kernel. Gamescope still can't
  start here (software Vulkan lacks VK_EXT_physical_device_drm), so `tests/gamescope/tag-test.sh xvfb` is the
  tagging check. A short-lived Ubuntu 24.04 guest (`lab-icesuite-desktop-gamescope`) was created and destroyed
  the same hour: noble has no Gamescope.
- 2026-12-25: `lab-icesuite-desktop-steam` (role `steam`, `lab.steam.env` on `feat/p1-real-steam-guest`)
  prepared for the owner's real-Steam sitting; shut down with its disk kept.

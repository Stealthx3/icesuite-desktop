# Usage Plan — icesuite-desktop
_Standard: TOKEN-USAGE-OPTIMIZATION-STANDARD v1.3 · Created 2026-12-25_
_Plan: Claude Max · weekly reset Wednesday ~21:00 Pacific · project share per IceSuite/SUITE-USAGE-PLAN.md_

## Routing (A)
Project default effort: medium
| Task type | Tier | Effort | Why |
|---|---|---|---|
| API design (P0), phase gates, reviews | opus | high | other apps build on the ABI; hard to change after 1.0 |
| Porting to the plan (steam, session, windows, launch, sandbox) | opus | medium | executing planned work against existing code |
| Lab runs, tests, PII scans, header regeneration | opus | low | mechanical, conclusion only |
| Refinement pass review (Wednesdays) | fable | per the suite rules | read-only review only (owner, 24 Dec) |

## Agents (B)
None so far: reads of IceBreaker and IceFin Player are narrow enough to do inline.

## Tools (C)
| Tool | Path | Scope | Replaces |
|---|---|---|---|
| gate | scripts/gate.sh | project | running the quality bar by hand |
| parity | tests/parity/run.py | project | comparing the port with the Python helper by hand |
| gen-header | scripts/gen-header.sh | project | running cbindgen by hand |
Candidates to watch: none

## Pacing (D)
| Session | Covers | Size | Checkpoint |
|---|---|---|---|
| 1 (25 Dec) | Repository, P0, P1 | L | branch per phase, sent to the coordinating session |
| 2 | P2 | M | branch |
| 3 | P3 | M | branch |

## Slides
None.

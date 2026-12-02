---
type: memory
title: CI test self_install_and_vendor_switch_modes fails on Linux and macOS, passes
kind: fact
scope: project:carvestone
category: gotcha
keys: [ci, self install, vendor, merge driver, linux, macos]
created: 2026-12-01T21:11:52+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

CI test self_install_and_vendor_switch_modes fails on Linux and macOS, passes on Windows
After `self vendor`, a second `self install --global` leaves merge.stone.driver on the vendored binary (crates/cli/tests/features/main.rs:504). Seen on the 578f93d CI run, 2026-12-01; it was hidden before by the cargo fmt failure. Cause not investigated.

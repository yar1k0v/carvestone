---
type: memory
title: CI test self_install_and_vendor_switch_modes failed on Linux and macOS because
kind: fact
scope: project:carvestone
category: fix
keys: [ci, self vendor, linux, macos, merge driver]
created: 2026-12-01T21:21:31+00:00
valid_from: 2026-12-01
checked: 2026-12-01
supersedes:
  - "[[library/memory/ci-test-self-install-and-vendor-switch]]"
origin: stone
---

CI test self_install_and_vendor_switch_modes failed on Linux and macOS because self vendor replaced the stone/ folder
Off Windows the binary is named `stone`, the store folder's name, so the vendored copy landed on the folder and renamed it to stone.old-*. Fixed in 57cb9ed (2026-12-01): the copy sits in .stone/ off Windows. Not reproduced locally (no Rust in WSL); read from the code and the CI log.

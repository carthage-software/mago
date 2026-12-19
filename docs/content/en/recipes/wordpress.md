+++
title = "WordPress recipe"
description = "Check a WordPress project with the mago-wordpress extension."
nav_order = 71
nav_section = "Recipes"
+++
# WordPress recipe

For WordPress, consider the community-maintained [`mago-wordpress` extension](https://github.com/rlorenzo/mago-wordpress). It adds WordPress Coding Standards rules, analyzer support, and presets for common WordPress standards.

See the [extension README](https://github.com/rlorenzo/mago-wordpress#readme) for installation and configuration instructions. The package is maintained independently of Mago, so check its documentation for supported Mago versions and current setup details.

## Built-in WordPress integration

Mago also ships a built-in [`wordpress` linter integration](/tools/linter/integrations/). The extension includes ports of its eight rules, and its presets leave the built-in integration disabled. When using an extension preset, do not enable `wordpress` separately under `[linter].integrations`.

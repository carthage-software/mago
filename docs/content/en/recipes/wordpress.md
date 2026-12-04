+++
title = "WordPress recipe"
description = "Check a WordPress project with the community rlorenzo/mago-wordpress extension."
nav_order = 80
nav_section = "Recipes"
+++
# WordPress recipe

For WordPress, use the community-maintained [`rlorenzo/mago-wordpress`](https://github.com/rlorenzo/mago-wordpress) extension. It ports the WordPress Coding Standards (WPCS) and most of [phpstan-wordpress](https://github.com/szepeviktor/phpstan-wordpress) to Mago:

- linter rules for every sniff in the `WordPress` standard that Mago's own rules don't cover, many of them with the fixes phpcbf makes;
- presets for `WordPress`, `WordPress-Extra` and `WordPress-Core` that turn off Mago's rules no WPCS sniff runs, apart from four security rules such as `no-ffi`;
- an analyzer plugin and preset for `mago analyze`;
- a `migrate` command that reads an existing `phpcs.xml` or `phpstan.neon`.

Its rules honor existing `phpcs:ignore` and `phpcs:disable` comments. Mago's core rules ignore them, so run `vendor/bin/mago-wordpress convert-comments --write` to rewrite them as `@mago-expect` pragmas. The steps below are the short version of its [README](https://github.com/rlorenzo/mago-wordpress#readme) and [docs](https://github.com/rlorenzo/mago-wordpress/tree/main/docs).

## Install

```sh
composer require --dev carthage-software/mago rlorenzo/mago-wordpress
```

## Configure

Create `mago.toml` next to `composer.json` and extend the preset for the phpcs standard the project used. `WordPress-Extra` is the usual one for plugins and themes:

```toml
extends = "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml"
php-version = "8.2"

[source]
paths = ["wp-content/themes/my-theme", "wp-content/plugins/my-plugin"]
excludes = ["**/vendor/**", "**/node_modules/**"]
```

In a plugin or theme repository, set `paths = ["."]`. The other presets are `wordpress.mago.toml` (the full `WordPress` standard) and `wordpress-core.mago.toml`.

The text domains, prefixes and minimum WordPress version go in `composer.json`:

```json
{
  "extra": {
    "mago-wordpress": {
      "text-domains": ["my-plugin"],
      "prefixes": ["myplugin"],
      "minimum-wp-version": "6.4"
    }
  }
}
```

A project with a `phpcs.xml` can skip both steps: `vendor/bin/mago-wordpress migrate --write` writes them from it. Without the block, the extension reads its settings from `phpcs.xml`. Once the block exists, it ignores `phpcs.xml`, so every setting you need has to be in the block.

## Run

Use the Mago binary that Composer installed, so that it matches the extension's protocol version:

```sh
vendor/bin/mago lint
```

phpcs also fails on warnings; pass `--minimum-fail-level warning` to keep that.

`mago lint` doesn't check `Generic.Classes.DuplicateClassName`, because that sniff needs every file at once. Run `mago analyze`, which reports it as `duplicate-definition`.

Format with `vendor/bin/mago-wordpress format`. It runs `mago format` and then the fixes that restore WordPress's spacing inside parentheses, which the formatter has no option for.

On code that phpcbf already formats, `mago-wordpress format` still changes the layout in places, such as adding trailing commas to multi-line calls. To leave that code as it is, run `mago lint` and `mago analyze` with the extension and keep phpcbf for formatting.

## Static analysis

To check types too, add the analyzer preset:

```toml
extends = [
    "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml",
    "vendor/rlorenzo/mago-wordpress/wordpress-analyzer.mago.toml",
]
```

Then run `vendor/bin/mago analyze`. The extension's analyzer plugin adds the WordPress functions and classes from [php-stubs/wordpress-stubs](https://github.com/php-stubs/wordpress-stubs) and the constants WordPress defines at runtime, so no `includes` entry is needed. It also checks `add_action()` and `add_filter()` callbacks and the docblocks before `apply_filters()` and `do_action()`. The preset reports roughly what PHPStan level 5 does. `convert-comments` rewrites `@phpstan-ignore` comments as well.

## Built-in WordPress settings

Mago also has a `wordpress` [linter integration](/tools/linter/integrations/). You don't need to set it: the extension ports its rules, and its presets leave the integration off.

Report WordPress-specific problems and requests in the [extension's issue tracker](https://github.com/rlorenzo/mago-wordpress/issues).

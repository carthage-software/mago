+++
title = "Configuring extension hosts"
description = "Configure extension commands, worker pools, environments, and safety limits."
nav_order = 30
nav_section = "Extensions"
+++
# Configuring extension hosts

Extension hosts are configured under `[extension-hosts]`. Each named entry describes one command replicated into a pool of identical worker processes.

```toml
[extension-hosts.framework]
enabled = true
command = ["php", ".mago/framework-worker.php"]
workers = 0
working-directory = "."
inherit-environment = true
environment = { APP_ENV = "analysis" }
maximum-payload-size = 67108864
request-timeout-ms = 30000
shutdown-timeout-ms = 250
stderr-tail-size = 65536
```

## Options

| Option | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | boolean | `true` | Whether Mago starts this host. A disabled host may omit `command`. |
| `command` | string list | `[]` | Executable followed by literal arguments. No shell parsing is performed. Required when enabled. |
| `workers` | non-negative integer | `0` | `0` selects an adaptive pool with Mago's thread count as its ceiling. A positive value starts exactly that many processes. |
| `working-directory` | path | config directory | Working directory inherited by every worker process. |
| `environment` | string map | `{}` | Variables added to, or replacing values in, the worker environment. |
| `inherit-environment` | boolean | `true` | Whether workers inherit Mago's process environment before `environment` is applied. |
| `maximum-payload-size` | positive integer | `67108864` | Maximum payload bytes accepted in one protocol frame. The maximum representable value is `4294967295`. |
| `request-timeout-ms` | positive integer | `30000` | Deadline for an outer request, including nested metadata and type-comparison requests. |
| `shutdown-timeout-ms` | non-negative integer | `250` | Grace period after shutdown before Mago forcibly terminates a worker. |
| `stderr-tail-size` | non-negative integer | `65536` | Trailing worker standard-error bytes retained for failure diagnostics. |

## Command resolution

`command` is passed directly to the operating system. Shell syntax, redirects, variable expansion, and pipelines are not interpreted.

```toml
# `php` is resolved through PATH. The script resolves from the config directory.
command = ["php", ".mago/worker.php", "--project=storefront"]
```

A bare executable name such as `php`, `node`, or `my-extension-host` is resolved through `PATH`. A relative executable containing a directory component, such as `./tools/extension-host`, resolves from the effective configuration file's directory. Remaining arguments are passed literally; the selected program interprets relative arguments from `working-directory`.

A file shared through [`extends`](/guide/configuration/#sharing-configuration-with-extends) is extended from directories that aren't known when it's written. In its `command`, `%dir%` is the directory of the file with the command, like PHP's `__DIR__`:

```toml
# vendor/some-org/mago-config/mago.toml
[extension-hosts.framework]
command = ["php", "%dir%/resources/worker.php"]
```

`%dir%` is replaced with an absolute path in every `command` element, in `working-directory` and in every `environment` value when the file is loaded. Such a file is extended with `extends = "composer:some-org/mago-config"`. Mago still starts the worker in `working-directory`, which defaults to the directory of the project's own configuration file.

## Adaptive and fixed pools

The default `workers = 0` uses an adaptive pool. It starts at most three processes to avoid unnecessary PHP startup and memory costs, then may grow toward the global Mago thread count when sustained request contention and observed callback time justify more processes. An analyzer host with parallel after-file or targeted work may proactively reach half of that capacity, rounded up, before dispatch.

Use a fixed pool when an extension has a known external constraint:

```toml
[extension-hosts.database-aware]
command = ["php", ".mago/database-worker.php"]
workers = 2
```

A fixed pool does not grow or shrink. Avoid configuring more workers than Mago threads unless the extension spends substantial time awaiting cooperative I/O.

## Environment isolation

To start from an empty environment and provide only explicit values:

```toml
[extension-hosts.isolated]
command = ["/usr/bin/php", ".mago/isolated-worker.php"]
inherit-environment = false
environment = {
  PATH = "/usr/bin:/bin",
  APP_ENV = "analysis",
}
```

Environment isolation is not a security sandbox. The worker retains the permissions of the Mago process.

## Cache directory

Mago gives each host of a project its own cache directory, creates it before the first worker starts, and passes its full path to the workers in `MAGO_EXTENSION_CACHE_DIR`. An extension can keep its own files there. If `environment` sets this variable, that value reaches the workers instead, and Mago creates no directory.

The directory is in `mago/extensions` under `$XDG_CACHE_HOME`, `%LOCALAPPDATA%` on Windows, or `~/.cache`. Without any of these, or when Mago cannot create the directory or write to it, Mago does not set the variable. Mago never cleans the directory, and you can delete it at any time.

PHP replaces `${NAME}` in a `-d` value with the environment variable, so OPcache can keep compiled files there between runs:

```toml
[extension-hosts.framework]
command = [
    "php",
    "-d", "opcache.enable_cli=1",
    "-d", "opcache.file_cache=${MAGO_EXTENSION_CACHE_DIR}",
    ".mago/framework-worker.php",
]
```

Without a cache directory, `opcache.file_cache` is empty and OPcache runs without its file cache. Do not add `opcache.file_cache_only=1`: PHP refuses to start when that option is set and `opcache.file_cache` is empty.

## Multiple hosts and extensions

Each host has its own command, limits, environment, and worker pool. One worker command may register several logical extensions:

```php
(new Worker(
    LaravelExtension::create(),
    PHPUnitExtension::create(),
))->run();
```

Across all enabled hosts, extension identifiers, linter issue codes, and analyzer plugin selectors must remain unique. Extension identifiers and analyzer plugin selectors are compared ASCII case-insensitively; linter rule codes are case-sensitive. External linter codes and analyzer selectors must not collide with their native counterparts. Every process in one pool must advertise identical registration metadata.

## Linter rule settings

Extension linter rules are configured under `[linter.rules]` by their code, with the same `enabled`, `level`, and `exclude` options as built-in rules:

```toml
[linter.rules]
"acme/no-eval" = { level = "warning", exclude = ["tests/"] }
```

See [extension rules](/tools/linter/configuration-reference/#extension-rules) for details.

## Analyzer plugin selection

Analyzer plugins declare whether they are enabled by default. Explicitly enable plugins by identifier or alias under `[analyzer]`:

```toml
[analyzer]
plugins = ["acme/laravel"]
```

When `disable-default-plugins = true`, only explicitly listed plugins run. This setting applies to Mago's built-in analyzer plugins and external analyzer plugins together.

## Layered configuration

Extension hosts participate in normal configuration merging. Host entries merge by their table name, so a project can inherit a host and disable or adjust it:

```toml
extends = "../mago.base.toml"

[extension-hosts.framework]
enabled = false
```

`command` is replaced rather than appended to, because it is an argv: a layer that declares its own command gets exactly that command, and a layer that does not keeps the inherited one. Every other key in the host table merges as usual.

See [Configuration](/guide/configuration/) for path resolution and merge precedence.

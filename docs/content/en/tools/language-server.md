+++
title = "Language server"
description = "Run Mago inside your editor through the Language Server Protocol. Experimental until Mago 2.0."
nav_order = 60
nav_section = "Tools"
+++
# Language server

`mago language-server` runs the analyzer, the linter, the guard and the formatter inside your editor. It speaks the [Language Server Protocol](https://microsoft.github.io/language-server-protocol/) (LSP), so any editor with an LSP client can use it.

> **The language server is experimental and not stable.** Its features, flags, settings and behaviour may change in any release. It becomes stable in Mago `2.0`. Until then, pin your Mago version if a change would disrupt your team, and [report what breaks](https://github.com/carthage-software/mago/issues).

## Installation

Install Mago first; see the [installation guide](/guide/installation/). The examples below expect `mago` on your `PATH`. To use the version your project pins, replace `mago` with `vendor/bin/mago`.

## Editor setup

The editor starts the server and talks to it over standard input and output. The command takes no `--stdio` flag.

### Zed

Use the official [Mago extension](https://github.com/carthage-software/mago-zed), together with Zed's PHP extension. It needs Mago `1.70.0` or later, and runs `vendor/bin/mago`, or the `mago` on your `PATH` if the project has none.

Once [zed-industries/extensions#8833](https://github.com/zed-industries/extensions/pull/8833) is merged, you can install it from Zed: open **Extensions** and search for "Mago". Until then, install [Rust](https://rustup.rs), clone [the repository](https://github.com/carthage-software/mago-zed), run `zed: install dev extension` from the command palette, and choose that folder. The "PHP Mago" extension that Zed already lists is not ours.

By default, Zed runs Phpactor for PHP as well. To use only Mago, add this to your Zed settings:

```json
{
    "languages": {
        "PHP": {
            "language_servers": ["mago"]
        }
    }
}
```

The extension's [README](https://github.com/carthage-software/mago-zed#settings) lists its other settings.

### Neovim

Neovim 0.11 or later. In your `init.lua`:

```lua
vim.lsp.config("mago", {
  cmd = { "mago", "language-server" },
  filetypes = { "php" },
  root_markers = { "mago.toml", "composer.json", ".git" },
})
vim.lsp.enable("mago")
```

### Helix

In `languages.toml`:

```toml
[language-server.mago]
command = "mago"
args = ["language-server"]

[[language]]
name = "php"
language-servers = ["mago"]
roots = ["mago.toml", "composer.json"]
```

Add `auto-format = true` under `[[language]]` to format on save.

### Visual Studio Code

There is no official extension. A generic client works, such as [Generic LSP Client (v2)](https://github.com/zsol/vscode-glspc). In `settings.json`:

```json
{
    "glspc.server.command": "mago",
    "glspc.server.commandArguments": ["language-server"],
    "glspc.server.languageId": ["php"]
}
```

### PhpStorm

Install the [LSP4IJ](https://github.com/redhat-developer/lsp4ij) plugin. Under **Settings | Languages & Frameworks | Language Servers (LSP4IJ)**, add a server with the command `mago language-server`, and map it to `*.php` files with the language ID `php`.

### Emacs

With Eglot:

```lisp
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs
               '((php-mode php-ts-mode) . ("mago" "language-server"))))
```

## Configuration

The server reads the same [configuration](/guide/configuration/) as the command line. Each folder you open uses its own `mago.toml`. When you change that file, the server loads the folder again.

[Global options](/fundamentals/command-line-interface/#global-options) work too, and go before the command. If your configuration file is not at the root of the project, pass it with `--config`. As on the command line, it then replaces the project's own `mago.toml`:

```sh
mago --config config/mago.toml language-server
```

### `[language-server]`

```toml
[language-server]
disable = ["inlay-hint", "code-lens"]
hide-zero-reference-code-lenses = true
restart-on = ["composer.lock"]
```

| Option | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `disable` | `string[]` | `[]` | Features to turn off. Restart the server after you turn one back on. |
| `hide-zero-reference-code-lenses` | `boolean` | `false` | Hide the reference count above declarations that nothing uses. |
| `restart-on` | `string[]` | `[]` | Files or directories, relative to the project, whose changes load the project again. |

`disable` accepts `call-hierarchy`, `code-action`, `code-lens`, `completion`, `definition`, `document-highlight`, `document-link`, `document-symbol`, `folding-range`, `formatting`, `hover`, `implementation`, `inlay-hint`, `range-formatting`, `references`, `rename`, `selection-range`, `signature-help`, `type-definition`, `type-hierarchy` and `workspace-symbol`.

Diagnostics follow the settings of the analyzer, the linter and the guard, baselines included. [Extensions](/extensions/overview/) run too. Add their files to `restart-on` to load them again when they change.

### Command flags

| Flag | Description |
| :--- | :--- |
| `--no-analyzer` | Turn off the analyzer. Syntax errors and basic navigation still work; features that need types do not. |
| `--no-linter` | Turn off the linter and its fixes. |
| `--no-guard` | Turn off the guard. |
| `--no-formatter` | Turn off formatting. |
| `-h`, `--help` | Print help and exit. |

### Client options

The server reads one initialization option, `hoverCodeLanguage`: the language of the code blocks in hovers. Set it to `php_only` if your editor highlights code without an opening `<?php` tag under that name. The default is `php`.

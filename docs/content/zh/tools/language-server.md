+++
title = "语言服务器"
description = "通过 Language Server Protocol 在编辑器中使用 Mago。在 Mago 2.0 之前为实验性功能。"
nav_order = 60
nav_section = "工具"
+++
# 语言服务器

`mago language-server` 在编辑器中运行分析器、Linter、guard 和格式化器。它使用 [Language Server Protocol](https://microsoft.github.io/language-server-protocol/)（LSP），任何带有 LSP 客户端的编辑器都可以使用。

> **语言服务器是实验性功能，并不稳定。** 它的功能、参数、设置和行为可能在任何版本中改变。它将在 Mago `2.0` 中稳定。在此之前，如果变动会影响你的团队，请固定 Mago 版本，并[报告遇到的问题](https://github.com/carthage-software/mago/issues)。

## 安装

请先安装 Mago，参见[安装指南](/guide/installation/)。下面的示例假定 `mago` 在 `PATH` 中。如需使用项目固定的版本，请把 `mago` 换成 `vendor/bin/mago`。

## 编辑器设置

编辑器启动服务器，并通过标准输入和标准输出与它通信。该命令不接受 `--stdio` 参数。

### Zed

使用官方的 [Mago 扩展](https://github.com/carthage-software/mago-zed)，并同时安装 Zed 的 PHP 扩展。它需要 Mago `1.70.0` 或更高版本，会运行 `vendor/bin/mago`；如果项目中没有，则运行 `PATH` 中的 `mago`。

[zed-industries/extensions#8833](https://github.com/zed-industries/extensions/pull/8833) 合并后，即可在 Zed 中安装：打开 **Extensions** 并搜索 “Mago”。在此之前，请安装 [Rust](https://rustup.rs)，克隆[该仓库](https://github.com/carthage-software/mago-zed)，在命令面板中运行 `zed: install dev extension`，然后选择该文件夹。Zed 中已有的 “PHP Mago” 扩展不是我们的。

默认情况下，Zed 还会为 PHP 运行 Phpactor。如果只想使用 Mago，请在 Zed 设置中加入：

```json
{
    "languages": {
        "PHP": {
            "language_servers": ["mago"]
        }
    }
}
```

其他设置请参阅该扩展的 [README](https://github.com/carthage-software/mago-zed#settings)。

### Neovim

需要 Neovim 0.11 或更高版本。在 `init.lua` 中：

```lua
vim.lsp.config("mago", {
  cmd = { "mago", "language-server" },
  filetypes = { "php" },
  root_markers = { "mago.toml", "composer.json", ".git" },
})
vim.lsp.enable("mago")
```

### Helix

在 `languages.toml` 中：

```toml
[language-server.mago]
command = "mago"
args = ["language-server"]

[[language]]
name = "php"
language-servers = ["mago"]
roots = ["mago.toml", "composer.json"]
```

在 `[[language]]` 下添加 `auto-format = true` 即可在保存时格式化。

### Visual Studio Code

目前没有官方扩展，可以使用通用客户端，例如 [Generic LSP Client (v2)](https://github.com/zsol/vscode-glspc)。在 `settings.json` 中：

```json
{
    "glspc.server.command": "mago",
    "glspc.server.commandArguments": ["language-server"],
    "glspc.server.languageId": ["php"]
}
```

### PhpStorm

安装 [LSP4IJ](https://github.com/redhat-developer/lsp4ij) 插件。在 **Settings | Languages & Frameworks | Language Servers (LSP4IJ)** 中添加一个服务器，命令为 `mago language-server`，并将它关联到 `*.php` 文件，语言 ID 为 `php`。

### Emacs

使用 Eglot：

```lisp
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs
               '((php-mode php-ts-mode) . ("mago" "language-server"))))
```

## 配置

服务器读取与命令行相同的[配置](/guide/configuration/)。每个打开的文件夹使用自己的 `mago.toml`。修改该文件后，服务器会重新加载该文件夹。

[全局参数](/fundamentals/command-line-interface/#global-options)同样有效，并且必须放在命令之前。如果配置文件不在项目根目录，请用 `--config` 传入。与命令行一样，它会取代项目自己的 `mago.toml`：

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

| 选项 | 类型 | 默认值 | 说明 |
| :--- | :--- | :--- | :--- |
| `disable` | `string[]` | `[]` | 要关闭的功能。重新启用某个功能后，请重启服务器。 |
| `hide-zero-reference-code-lenses` | `boolean` | `false` | 隐藏未被使用的声明上方的引用计数。 |
| `restart-on` | `string[]` | `[]` | 相对于项目的文件或目录，其变动会重新加载项目。 |

`disable` 接受 `call-hierarchy`、`code-action`、`code-lens`、`completion`、`definition`、`document-highlight`、`document-link`、`document-symbol`、`folding-range`、`formatting`、`hover`、`implementation`、`inlay-hint`、`range-formatting`、`references`、`rename`、`selection-range`、`signature-help`、`type-definition`、`type-hierarchy` 和 `workspace-symbol`。

诊断遵循分析器、Linter 和 guard 的设置，包括 baseline。[扩展](/en/extensions/overview/)也会运行。把扩展的文件加入 `restart-on`，它们更改后就会重新加载。

### 命令参数

| 参数 | 说明 |
| :--- | :--- |
| `--no-analyzer` | 关闭分析器。语法错误和基本导航仍然可用，依赖类型的功能不可用。 |
| `--no-linter` | 关闭 Linter 及其修复。 |
| `--no-guard` | 关闭 guard。 |
| `--no-formatter` | 关闭格式化。 |
| `-h`、`--help` | 打印帮助并退出。 |

### 客户端选项

服务器读取一个初始化选项 `hoverCodeLanguage`，即悬停内容中代码块的语言。如果你的编辑器用 `php_only` 这个名称高亮没有 `<?php` 开始标签的代码，请设为 `php_only`。默认值为 `php`。

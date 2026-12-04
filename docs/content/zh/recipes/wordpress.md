+++
title = "WordPress 实用方案"
description = "使用社区维护的 rlorenzo/mago-wordpress 扩展检查 WordPress 项目。"
nav_order = 80
nav_section = "实用方案"
+++
# WordPress 实用方案

对于 WordPress,请使用社区维护的 [`rlorenzo/mago-wordpress`](https://github.com/rlorenzo/mago-wordpress) 扩展。它把 WordPress 编码标准(WPCS)和 [phpstan-wordpress](https://github.com/szepeviktor/phpstan-wordpress) 的大部分功能移植到了 Mago:

- 为 `WordPress` 标准中 Mago 自带规则尚未覆盖的每个 sniff 提供 linter 规则,其中不少规则支持与 phpcbf 相同的自动修复;
- `WordPress`、`WordPress-Extra` 和 `WordPress-Core` 三个预设,它们关闭了没有对应 WPCS sniff 的 Mago 规则,但保留了 `no-ffi` 等四条安全规则;
- 用于 `mago analyze` 的分析器插件和预设;
- 一个读取现有 `phpcs.xml` 或 `phpstan.neon` 的 `migrate` 命令。

该扩展的规则会遵循现有的 `phpcs:ignore` 和 `phpcs:disable` 注释。Mago 的核心规则会忽略这些注释;`vendor/bin/mago-wordpress convert-comments --write` 会把它们改写为 `@mago-expect` 指令。以它的 [README](https://github.com/rlorenzo/mago-wordpress#readme) 和[文档](https://github.com/rlorenzo/mago-wordpress/tree/main/docs)为准,下面是简要步骤。

## 安装

```sh
composer require --dev carthage-software/mago rlorenzo/mago-wordpress
```

## 配置

在 `composer.json` 旁边创建 `mago.toml`,并继承与项目原先所用 phpcs 标准对应的预设。插件和主题通常使用 `WordPress-Extra`:

```toml
extends = "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml"
php-version = "8.2"

[source]
paths = ["wp-content/themes/my-theme", "wp-content/plugins/my-plugin"]
excludes = ["**/vendor/**", "**/node_modules/**"]
```

在插件或主题的仓库中,设置 `paths = ["."]`。另外两个预设是 `wordpress.mago.toml`(完整的 `WordPress` 标准)和 `wordpress-core.mago.toml`。

文本域、前缀和最低 WordPress 版本写在 `composer.json` 中:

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

已有 `phpcs.xml` 的项目可以跳过这两步:`vendor/bin/mago-wordpress migrate --write` 会根据它生成这些配置。没有这个配置块时,扩展会从 `phpcs.xml` 读取设置;一旦有了这个配置块,`phpcs.xml` 就会被忽略,所以请把需要的设置都写进去。

## 运行

使用 Composer 安装的 Mago 可执行文件,使其与扩展的协议版本一致:

```sh
vendor/bin/mago lint
```

phpcs 遇到警告也会失败;如需保持这一行为,请传入 `--minimum-fail-level warning`。

`mago lint` 不检查 `Generic.Classes.DuplicateClassName`,因为该 sniff 需要同时分析所有文件;请运行 `mago analyze`,它会将其报告为 `duplicate-definition`。

格式化时,请运行 `vendor/bin/mago-wordpress format`,而不是 `mago format`。它会先运行 `mago format`,再按 WordPress 编码标准恢复括号内的空格。格式化器本身没有对应的选项。

对于已经由 phpcbf 格式化过的代码,`mago-wordpress format` 仍会在一些地方改变排版,例如为多行函数调用添加尾随逗号。如果想保持这些代码不变,请配合扩展运行 `mago lint` 和 `mago analyze`,格式化仍交给 phpcbf。

## 静态分析

如果还要检查类型,请加上分析器预设:

```toml
extends = [
    "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml",
    "vendor/rlorenzo/mago-wordpress/wordpress-analyzer.mago.toml",
]
```

然后运行 `vendor/bin/mago analyze`。扩展的分析器插件会加入 [php-stubs/wordpress-stubs](https://github.com/php-stubs/wordpress-stubs) 中的 WordPress 函数和类,以及 WordPress 在运行时定义的常量,无需配置 `includes`。它还会检查 `add_action()` 和 `add_filter()` 的回调,以及 `apply_filters()` 和 `do_action()` 之前的文档块。该预设报告的问题与 PHPStan 5 级大致相同。`convert-comments` 也会改写 `@phpstan-ignore` 注释。

## 内置的 WordPress 设置

Mago 还有一个 `wordpress` [linter 集成](/tools/linter/integrations/)。你不需要启用它:扩展移植了它的规则,并且扩展的预设不会启用该集成。

请在[扩展的问题跟踪器](https://github.com/rlorenzo/mago-wordpress/issues)中报告 WordPress 特有的问题和需求。

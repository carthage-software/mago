+++
title = "FAQ"
description = "Common questions about Mago, the project, and what does and does not belong in it."
nav_order = 10
nav_section = "Reference"
+++
# FAQ

## Why the name "Mago"?

The project was originally named "fennec", after the fennec fox native to North Africa. A name conflict with another tool forced a rename.

We picked "Mago" to stay close to our roots at Carthage Software. Mago of Carthage was an ancient Carthaginian writer known as the "Father of Agriculture". As he cultivated the land, the tool aims to help developers cultivate their codebases.

The name has a useful double meaning. In Spanish and Italian, "mago" means "magician" or "wizard". The logo captures both: a fennec fox in a wizard's hat and robe, with the ancient Carthaginian symbol of Tanit on its garments.

## How do you pronounce Mago?

`/ˈmɑːɡoʊ/`, "mah-go". Two syllables: "ma" as in "mama", "go" as in "go".

## Does Mago have a language server (LSP)?

It has one: run [`mago language-server`](/tools/language-server/). It is experimental and not stable. Its features, flags and behaviour may change in any release. It becomes stable in `2.0`.

For why `1.0.0` shipped without it, see the blog post [Why Mago 1.0.0 Won't Ship With an LSP](https://carthage.software/en/blog/article/Why-Mago-1-0-0-Won-t-Ship-With-an-LSP).

## Will Mago offer editor extensions (VS Code, etc.)?

Only for Zed: [`mago-zed`](https://github.com/carthage-software/mago-zed). There is no official extension for any other editor.

Once [zed-industries/extensions#8833](https://github.com/zed-industries/extensions/pull/8833) is merged, you can install it from Zed, under **Extensions**. Until then, [install it by hand](/tools/language-server/#zed).

Other editors with an LSP client (Helix, Neovim, or VS Code with a generic client) work with the [language server](/tools/language-server/#editor-setup). We encourage the community to build editor-specific wrappers and are happy to feature well-regarded ones on the website.

## Will Mago support analyzer plugins?

It already does, through [extensions](/extensions/overview/). An extension can add analyzer plugins and linter rules. It runs as a separate program that Mago talks to, so you can write it in any language. Mago comes with an SDK for PHP.

To write one, see [Getting started](/extensions/getting-started/).

## What other PHP tools does Mago plan to replace?

The longer-term vision is for Mago to be a complete QA and development utility for PHP. The formatter, linter, and analyzer are the focus for `1.0.0`. Beyond that, planned tools include:

- A PHP version manager.
- A PHP extension installer.
- A migration helper for upgrading PHP versions, frameworks, or libraries.

## Will Mago implement a Composer alternative?

No. Composer is a fantastic tool, and most of its work is I/O-bound. A Rust rewrite would not gain much speed, would fragment the ecosystem, and would make it very difficult to support Composer's PHP-based plugin architecture.

## Will Mago implement a PHP runtime?

No. The PHP runtime is enormous. Even very large efforts (Facebook's HHVM, VK's KPHP) struggled to reach full parity with the Zend Engine. A smaller project cannot do better, and the result would only fragment the community. Mago focuses on tooling, not on runtimes.

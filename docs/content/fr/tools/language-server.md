+++
title = "Serveur de langage"
description = "Utiliser Mago dans votre éditeur grâce au Language Server Protocol. Expérimental jusqu'à Mago 2.0."
nav_order = 60
nav_section = "Tools"
+++
# Serveur de langage

`mago language-server` lance l'analyseur, le linter, le guard et le formateur dans votre éditeur. Il parle le [Language Server Protocol](https://microsoft.github.io/language-server-protocol/) (LSP) : tout éditeur doté d'un client LSP peut donc l'utiliser.

> **Le serveur de langage est expérimental et n'est pas stable.** Ses fonctions, ses drapeaux, ses réglages et son comportement peuvent changer à chaque version. Il deviendra stable avec Mago `2.0`. D'ici là, figez votre version de Mago si un changement risque de gêner votre équipe, et [signalez ce qui ne marche pas](https://github.com/carthage-software/mago/issues).

## Installation

Installez d'abord Mago ; voir le [guide d'installation](/guide/installation/). Les exemples ci-dessous supposent que `mago` est dans votre `PATH`. Pour utiliser la version figée par votre projet, remplacez `mago` par `vendor/bin/mago`.

## Configurer votre éditeur

L'éditeur démarre le serveur et lui parle par l'entrée et la sortie standard. La commande n'accepte pas de drapeau `--stdio`.

### Zed

Utilisez l'[extension Mago](https://github.com/carthage-software/mago-zed) officielle, avec l'extension PHP de Zed. Elle demande Mago `1.70.0` ou plus récent, et lance `vendor/bin/mago`, ou le `mago` de votre `PATH` si le projet n'en a pas.

Une fois [zed-industries/extensions#8833](https://github.com/zed-industries/extensions/pull/8833) fusionnée, vous pourrez l'installer depuis Zed : ouvrez **Extensions** et cherchez « Mago ». D'ici là, installez [Rust](https://rustup.rs), clonez [le dépôt](https://github.com/carthage-software/mago-zed), lancez `zed: install dev extension` depuis la palette de commandes, puis choisissez ce dossier. L'extension « PHP Mago » déjà présente dans Zed n'est pas la nôtre.

Par défaut, Zed lance aussi Phpactor pour PHP. Pour n'utiliser que Mago, ajoutez ceci à vos réglages Zed :

```json
{
    "languages": {
        "PHP": {
            "language_servers": ["mago"]
        }
    }
}
```

Le [README](https://github.com/carthage-software/mago-zed#settings) de l'extension décrit ses autres réglages.

### Neovim

Neovim 0.11 ou plus récent. Dans votre `init.lua` :

```lua
vim.lsp.config("mago", {
  cmd = { "mago", "language-server" },
  filetypes = { "php" },
  root_markers = { "mago.toml", "composer.json", ".git" },
})
vim.lsp.enable("mago")
```

### Helix

Dans `languages.toml` :

```toml
[language-server.mago]
command = "mago"
args = ["language-server"]

[[language]]
name = "php"
language-servers = ["mago"]
roots = ["mago.toml", "composer.json"]
```

Ajoutez `auto-format = true` sous `[[language]]` pour formater à l'enregistrement.

### Visual Studio Code

Il n'y a pas d'extension officielle. Un client générique convient, comme [Generic LSP Client (v2)](https://github.com/zsol/vscode-glspc). Dans `settings.json` :

```json
{
    "glspc.server.command": "mago",
    "glspc.server.commandArguments": ["language-server"],
    "glspc.server.languageId": ["php"]
}
```

### PhpStorm

Installez le plugin [LSP4IJ](https://github.com/redhat-developer/lsp4ij). Dans **Settings | Languages & Frameworks | Language Servers (LSP4IJ)**, ajoutez un serveur avec la commande `mago language-server`, puis associez-le aux fichiers `*.php` avec l'identifiant de langage `php`.

### Emacs

Avec Eglot :

```lisp
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs
               '((php-mode php-ts-mode) . ("mago" "language-server"))))
```

## Configuration

Le serveur lit la même [configuration](/guide/configuration/) que la ligne de commande. Chaque dossier ouvert utilise son propre `mago.toml`. Quand vous modifiez ce fichier, le serveur recharge le dossier.

Les [options globales](/fundamentals/command-line-interface/#global-options) marchent aussi et se placent avant la commande. Si votre fichier de configuration n'est pas à la racine du projet, passez-le avec `--config`. Comme en ligne de commande, il remplace alors le `mago.toml` du projet :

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

| Option | Type | Défaut | Description |
| :--- | :--- | :--- | :--- |
| `disable` | `string[]` | `[]` | Fonctions à désactiver. Redémarrez le serveur après en avoir réactivé une. |
| `hide-zero-reference-code-lenses` | `boolean` | `false` | Masque le nombre de références au-dessus des déclarations que rien n'utilise. |
| `restart-on` | `string[]` | `[]` | Fichiers ou dossiers, relatifs au projet, dont la modification recharge le projet. |

`disable` accepte `call-hierarchy`, `code-action`, `code-lens`, `completion`, `definition`, `document-highlight`, `document-link`, `document-symbol`, `folding-range`, `formatting`, `hover`, `implementation`, `inlay-hint`, `range-formatting`, `references`, `rename`, `selection-range`, `signature-help`, `type-definition`, `type-hierarchy` et `workspace-symbol`.

Les diagnostics suivent les réglages de l'analyseur, du linter et du guard, baselines comprises. Les [extensions](/en/extensions/overview/) tournent aussi. Ajoutez leurs fichiers à `restart-on` pour les recharger quand ils changent.

### Drapeaux de la commande

| Drapeau | Description |
| :--- | :--- |
| `--no-analyzer` | Désactive l'analyseur. Les erreurs de syntaxe et la navigation de base marchent encore ; les fonctions qui ont besoin des types, non. |
| `--no-linter` | Désactive le linter et ses corrections. |
| `--no-guard` | Désactive le guard. |
| `--no-formatter` | Désactive le formatage. |
| `-h`, `--help` | Affiche l'aide et quitte. |

### Options du client

Le serveur lit une option d'initialisation, `hoverCodeLanguage` : le langage des blocs de code au survol. Mettez `php_only` si votre éditeur colore sous ce nom le code sans balise `<?php`. La valeur par défaut est `php`.

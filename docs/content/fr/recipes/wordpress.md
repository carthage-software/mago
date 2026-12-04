+++
title = "Recette WordPress"
description = "Vérifier un projet WordPress avec l'extension communautaire rlorenzo/mago-wordpress."
nav_order = 80
nav_section = "Recettes"
+++
# Recette WordPress

Pour WordPress, utilisez l'extension communautaire [`rlorenzo/mago-wordpress`](https://github.com/rlorenzo/mago-wordpress). Elle porte les WordPress Coding Standards (WPCS) et la majeure partie de [phpstan-wordpress](https://github.com/szepeviktor/phpstan-wordpress) vers Mago :

- des règles de linter pour chaque sniff du standard `WordPress` que les règles de Mago ne couvrent pas, dont beaucoup avec les corrections de phpcbf ;
- des préréglages pour `WordPress`, `WordPress-Extra` et `WordPress-Core` qui désactivent les règles de Mago qu'aucun sniff WPCS n'applique, sauf quatre règles de sécurité comme `no-ffi` ;
- un plugin d'analyse et un préréglage pour `mago analyze` ;
- une commande `migrate` qui lit un `phpcs.xml` ou un `phpstan.neon` existant.

Ses règles respectent les commentaires `phpcs:ignore` et `phpcs:disable` existants. Les règles de base de Mago les ignorent ; `vendor/bin/mago-wordpress convert-comments --write` les réécrit en pragmas `@mago-expect`. Son [README](https://github.com/rlorenzo/mago-wordpress#readme) et sa [documentation](https://github.com/rlorenzo/mago-wordpress/tree/main/docs) font référence ; les étapes ci-dessous en sont la version courte.

## Installation

```sh
composer require --dev carthage-software/mago rlorenzo/mago-wordpress
```

## Configuration

Créez `mago.toml` à côté de `composer.json` et étendez le préréglage du standard phpcs que le projet utilisait. `WordPress-Extra` est le plus courant pour les plugins et les thèmes :

```toml
extends = "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml"
php-version = "8.2"

[source]
paths = ["wp-content/themes/my-theme", "wp-content/plugins/my-plugin"]
excludes = ["**/vendor/**", "**/node_modules/**"]
```

Dans le dépôt d'un plugin ou d'un thème, indiquez `paths = ["."]`. Les autres préréglages sont `wordpress.mago.toml` (le standard `WordPress` complet) et `wordpress-core.mago.toml`.

Les domaines de traduction, les préfixes et la version minimale de WordPress vont dans `composer.json` :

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

Un projet qui a un `phpcs.xml` peut sauter ces deux étapes : `vendor/bin/mago-wordpress migrate --write` génère ces réglages à partir de ce fichier. Sans ce bloc, l'extension lit ses réglages dans `phpcs.xml` ; dès que le bloc existe, `phpcs.xml` est ignoré, donc mettez-y tous les réglages nécessaires.

## Exécution

Utilisez le binaire Mago installé par Composer, pour qu'il corresponde à la version du protocole de l'extension :

```sh
vendor/bin/mago lint
```

phpcs échoue aussi sur les avertissements ; passez `--minimum-fail-level warning` pour garder ce comportement.

`mago lint` ne vérifie pas `Generic.Classes.DuplicateClassName`, qui a besoin de tous les fichiers à la fois ; lancez `mago analyze`, qui le signale sous le nom `duplicate-definition`.

Pour formater, lancez `vendor/bin/mago-wordpress format` plutôt que `mago format`. Cette commande lance `mago format`, puis applique les corrections qui rétablissent l'espacement WordPress à l'intérieur des parenthèses. Le formateur n'a pas d'option pour cet espacement.

Sur du code déjà formaté par phpcbf, `mago-wordpress format` modifie encore la mise en page par endroits, par exemple en ajoutant une virgule finale aux appels sur plusieurs lignes. Pour laisser ce code tel quel, lancez `mago lint` et `mago analyze` avec l'extension et gardez phpcbf pour le formatage.

## Analyse statique

Pour vérifier aussi les types, ajoutez le préréglage d'analyse :

```toml
extends = [
    "vendor/rlorenzo/mago-wordpress/wordpress-extra.mago.toml",
    "vendor/rlorenzo/mago-wordpress/wordpress-analyzer.mago.toml",
]
```

Lancez ensuite `vendor/bin/mago analyze`. Le plugin d'analyse de l'extension ajoute les fonctions et classes WordPress de [php-stubs/wordpress-stubs](https://github.com/php-stubs/wordpress-stubs) et les constantes que WordPress définit à l'exécution, sans qu'une entrée `includes` soit nécessaire. Il vérifie aussi les callbacks de `add_action()` et `add_filter()` et les docblocks avant `apply_filters()` et `do_action()`. Le préréglage signale à peu près ce que signale PHPStan au niveau 5. `convert-comments` réécrit aussi les commentaires `@phpstan-ignore`.

## Réglages WordPress intégrés

Mago a aussi une [intégration de linter](/tools/linter/integrations/) `wordpress`. Vous n'avez pas besoin de l'activer : l'extension reprend ses règles, et ses préréglages laissent l'intégration désactivée.

Signalez les problèmes et demandes propres à WordPress dans le [suivi de tickets de l'extension](https://github.com/rlorenzo/mago-wordpress/issues).

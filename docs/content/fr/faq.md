+++
title = "FAQ"
description = "Questions fréquentes sur Mago, le projet, et ce qui y a sa place ou non."
nav_order = 10
nav_section = "Référence"
+++
# FAQ

## Pourquoi le nom « Mago » ?

Le projet s'appelait à l'origine « fennec », d'après le fennec, renard du désert d'Afrique du Nord. Un conflit de nom avec un autre outil a forcé un changement.

Nous avons choisi « Mago » pour rester proches de nos racines chez Carthage Software. Mago de Carthage était un écrivain carthaginois antique connu comme le « Père de l'Agriculture ». Tout comme il cultivait la terre, l'outil vise à aider les développeurs à cultiver leurs bases de code.

Le nom a un double sens utile. En espagnol et en italien, « mago » signifie « magicien » ou « sorcier ». Le logo capture les deux : un fennec coiffé d'un chapeau et d'une robe de sorcier, avec l'ancien symbole carthaginois de Tanit sur ses vêtements.

## Comment prononce-t-on Mago ?

`/ˈmɑːɡoʊ/`, « ma-go ». Deux syllabes : « ma » comme dans « maman », « go » comme dans « go ».

## Mago a-t-il un serveur de langage (LSP) ?

Il en a un : lancez [`mago language-server`](/tools/language-server/). Il est expérimental et n'est pas stable. Ses fonctions, ses drapeaux et son comportement peuvent changer à chaque version. Il deviendra stable avec la `2.0`.

Pour savoir pourquoi la `1.0.0` est sortie sans lui, voir le billet de blog [Why Mago 1.0.0 Won't Ship With an LSP](https://carthage.software/en/blog/article/Why-Mago-1-0-0-Won-t-Ship-With-an-LSP).

## Mago proposera-t-il des extensions d'éditeur (VS Code, etc.) ?

Seulement pour Zed : [`mago-zed`](https://github.com/carthage-software/mago-zed). Aucun autre éditeur n'a d'extension officielle.

Une fois [zed-industries/extensions#8833](https://github.com/zed-industries/extensions/pull/8833) fusionnée, vous pourrez l'installer depuis Zed, dans **Extensions**. D'ici là, [installez-la à la main](/tools/language-server/#zed).

Les autres éditeurs dotés d'un client LSP (Helix, Neovim, ou VS Code avec un client générique) fonctionnent avec le [serveur de langage](/tools/language-server/#editor-setup). Nous encourageons la communauté à construire des wrappers spécifiques à un éditeur et serons heureux de mettre en avant les plus appréciés sur le site.

## Mago prendra-t-il en charge des plugins d'analyseur ?

C'est déjà le cas, grâce aux [extensions](/en/extensions/overview/). Une extension peut ajouter des plugins d'analyseur et des règles de linter. C'est un programme séparé avec lequel Mago communique : vous pouvez donc l'écrire dans n'importe quel langage. Mago est livré avec un SDK pour PHP.

Pour en écrire une, voir [Getting started](/en/extensions/getting-started/) (en anglais).

## Quels autres outils PHP Mago prévoit-il de remplacer ?

La vision à plus long terme est que Mago soit un utilitaire complet de qualité et de développement pour PHP. Le formateur, le linter et l'analyseur sont la priorité pour la `1.0.0`. Au-delà, les outils prévus incluent :

- Un gestionnaire de versions PHP.
- Un installateur d'extensions PHP.
- Un assistant de migration pour mettre à niveau les versions de PHP, les frameworks ou les bibliothèques.

## Mago implémentera-t-il une alternative à Composer ?

Non. Composer est un outil fantastique, et l'essentiel de son travail est lié aux I/O. Une réécriture en Rust n'apporterait pas grand-chose en vitesse, fragmenterait l'écosystème et rendrait très difficile la prise en charge de l'architecture de plugins de Composer basée sur PHP.

## Mago implémentera-t-il un runtime PHP ?

Non. Le runtime PHP est énorme. Même de très gros efforts (HHVM de Facebook, KPHP de VK) ont eu du mal à atteindre la pleine parité avec le moteur Zend. Un projet plus petit ne peut pas faire mieux, et le résultat ne ferait que fragmenter la communauté. Mago se concentre sur l'outillage, pas sur les runtimes.

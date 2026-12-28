# rustyFront

L'interface graphique de rustyClipboad, faite avec [Slint](https://slint.dev)
d'après la maquette Figma

Elle ne touche jamais au presse-papiers : elle affiche ce que rustyBack lui
envoie, et lui transmet les clics. Les commandes pour compiler sont dans le
[README principal](../README.md).

## Organisation

```
ui/                       l'apparence
├── app.slint             la fenêtre, la barre latérale, le titre des pages
├── theme.slint           les couleurs (Rust, Violet, Neutre, clair, sombre) et les icônes
├── components.slint      les briques communes : boutons, coins arrondis...
├── clip-card.slint       la carte d'un texte copié
├── state.slint           les données échangées avec le code Rust
├── icons/                les icônes de la maquette
└── pages/                une page par fichier
src/                      la logique
├── lib.rs                le routeur : relie chaque bouton à une commande
└── app/
    ├── link.rs           la liaison avec rustyBack
    ├── store.rs          la liste, l'historique et la recherche (avec les tests)
    ├── kind.rs           devine le type d'un texte : lien, code, nombre...
    ├── color.rs          retient la couleur « Neutre »
    ├── dates.rs          « Aujourd'hui », « Hier », les heures
    └── window.rs         les coins arrondis de la fenêtre
```

Pour changer une couleur : `ui/theme.slint`. Pour changer un texte ou une taille :
la page concernée dans `ui/pages/`.

## Les fichiers .slint

Slint est une bibliothèque Rust : rien à installer. `build.rs` transforme les
fichiers `.slint` en code Rust pendant la compilation, et tout se retrouve dans
l'exe. En option, l'extension « Slint » de VS Code ajoute les couleurs et un
aperçu en direct.

## Licence de Slint

Slint est gratuit pour une application de bureau, à condition d'afficher son
logo. Il est dans la page « À propos » (`ui/pages/about.slint`) et dans le README
principal : ne le retire pas des deux.

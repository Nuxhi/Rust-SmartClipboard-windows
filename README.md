# rustyClipboad

Un presse-papiers multiple pour Windows : copie 1, 2, 3 puis colle 1, 2, 3.
Version Rust, native et sans IA, de SmartClipboard-IA.

```
Rust-SmartClipboard-windows/
├── src/main.rs   le point d'entrée : démarre le presse-papiers ou l'interface
├── rustyBack/    le code du presse-papiers (icône près de l'horloge, raccourcis)
├── rustyFront/   le code de l'interface graphique
├── icone/        l'icône de l'application (dessins .svg et fichier .ico)
├── build.rs      ajoute l'icône et la version à rusty.exe
├── outils/       le script qui crée le fichier des licences
└── target/       les fichiers compilés (créé par cargo, jamais à modifier)
```

Le code est séparé en deux dossiers, mais il n'y a qu'un seul programme : `rusty.exe`.

## Commandes

Il suffit d'avoir Rust. Slint et le reste sont téléchargés par `cargo`.
À lancer depuis ce dossier :

```powershell
cargo run              # compiler et lancer (développement)
cargo test             # lancer tous les tests
cargo build --release  # créer target\release\rusty.exe, le programme final
```

Fermer la fenêtre laisse le presse-papiers actif près de l'horloge : `cargo run`
ne rend donc la main qu'après « Quitter » dans le menu de l'icône.

Avant de recompiler, quitte l'application depuis son icône : Windows interdit de
remplacer un programme ouvert.

## Publier une version

1. Changer `version` dans le `Cargo.toml` principal.
2. Pousser sur `main`.

GitHub lance alors les tests. S'ils passent, il crée le tag (`v0.3.2` par exemple)
et la release, avec `rusty.exe` et les fichiers de licences. La plus récente est marquée
« Latest », les anciennes restent disponibles. Si la version n'a pas changé, seuls
les tests sont lancés. Tout est dans `.github/workflows/release.yml`.

## Comment les deux se parlent

Quand elle est ouverte, l'interface est une deuxième copie de `rusty.exe`. La
fermer rend toute sa mémoire, et le clavier n'est jamais ralenti par l'affichage.

L'interface envoie une commande (« vide la liste »), le presse-papiers l'exécute
et renvoie son état complet, que l'interface affiche. Tous les messages sont
décrits dans un seul fichier, utilisé des deux côtés :
`rustyBack/src/app/protocol.rs`. Rien ne passe par le réseau.

Pour ajouter une action :
1. l'ajouter à `Command` dans `protocol.rs` (et dans `encode` et `decode`) ;
2. la router dans `on_front_command`, dans `rustyBack/src/lib.rs` ;
3. l'envoyer depuis `connect`, dans `rustyFront/src/lib.rs`.

## Données enregistrées

L'historique et les réglages sont dans `%APPDATA%\rustyClipboad`. L'historique
est chiffré par Windows : seul ton compte utilisateur peut le relire.

## Licence

rustyClipboad est distribué sous licence [MIT](LICENSE).

Les licences des bibliothèques contenues dans `rusty.exe` sont réunies dans
[LICENCES-TIERCES.txt](LICENCES-TIERCES.txt). **À joindre à l'exe 

```powershell
python outils/licences.py
```

Son interface est faite avec [Slint](https://slint.dev), utilisé sous sa licence
gratuite. Elle demande d'afficher ce logo, ici et dans la page « À propos » de
l'application :

[![#MadeWithSlint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg)](https://slint.dev)

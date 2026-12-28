# rustyBack

Le presse-papiers de rustyClipboad, qui tourne en arrière-plan.
Les commandes pour compiler sont dans le [README principal](../README.md).

## Raccourcis

| Raccourci | Effet |
|---|---|
| Ctrl + C | Ajoute le texte à la liste (Ctrl+X et clic droit > Copier aussi) |
| Ctrl + V | Colle le prochain texte de la liste |
| Ctrl + Shift + V | Colle toute la liste d'un coup (séparateur au choix dans l'interface) |
| Ctrl + Alt + H | Affiche ou cache le HUD |

Quand la liste est vide, Ctrl+V recolle le dernier texte, comme Windows.

Sur l'icône à côté de l'horloge, le clic gauche ouvre l'interface. Le clic droit
ouvre un menu : choisir l'ordre, afficher le HUD, vider la liste, désactiver
l'application, quitter.
Sa couleur indique l'état : bleu = 1 2 3, orange = 3 2 1, gris = désactivé.

## Le HUD

Un petit panneau sombre et transparent, toujours au premier plan. Il montre les
cinq prochains textes, avec en orange celui que Ctrl+V va coller. Rien n'est en
orange si Ctrl+V doit coller autre chose, comme une image copiée entre-temps.

On le déplace à la souris. Sa position, et le fait qu'il soit affiché ou non,
sont retenus dans `%APPDATA%\rustyClipboad\hud.bin`. Il ne prend jamais le focus,
et n'est redessiné que lorsque la liste change.

## Organisation

```
src/
├── lib.rs                    le routeur : reçoit les événements et les distribue
└── app/
    ├── mod.rs                liste des modules
    ├── clipboard_manager.rs  que faire quand on copie ou colle
    ├── queue.rs              la liste des textes et leur ordre (avec les tests)
    ├── history.rs            l'historique et sa durée de conservation
    ├── source.rs             trouver l'application d'où vient un texte
    ├── storage.rs            les fichiers : réglages et historique chiffré
    ├── protocol.rs           les messages échangés avec rustyFront
    ├── launcher.rs           ouvrir l'interface, démarrer avec Windows
    ├── clipboard.rs          lire et écrire le presse-papiers (ex pyperclip)
    ├── keyboard.rs           détecter et simuler les touches (ex keyboard)
    ├── tray.rs               l'icône et le contenu de son menu (ex pystray)
    ├── menu.rs               l'affichage du menu (arrondis, clair ou sombre)
    ├── hud.rs                le HUD : les prochains textes, toujours visibles
    ├── gdi.rs                ce que le menu et le HUD demandent à Windows pour dessiner
    └── canvas.rs             dessiner des formes arrondies
```

## Limites connues

- Seuls les textes sont mis en liste. Une image ou des fichiers copiés se
  collent normalement ; la liste reprend à la prochaine copie de texte.
- Un texte repris dans la liste est collé sans mise en forme, sauf s'il est
  encore dans le presse-papiers (copier une fois, coller une fois).
- Clic droit > Coller ne passe pas par la liste.
- Si un autre programme utilise déjà Ctrl+Alt+H, le HUD s'affiche seulement
  depuis le menu de l'icône.
- Les textes du HUD sont visibles à l'écran, donc aussi sur une capture ou
  pendant un partage d'écran.
- Windows interdit d'intercepter le clavier des fenêtres lancées en
  administrateur, sauf si rustyClipboad l'est aussi.
- Les mots de passe signalés comme privés par leur gestionnaire se collent
  normalement et ne sont jamais enregistrés.
- L'application d'origine peut manquer ou se tromper : certaines ne se déclarent
  pas, on prend alors la fenêtre active.
- La liste à coller n'est pas conservée à la fermeture ; l'historique, si.
- L'historique garde 1000 textes au maximum, de 100 000 caractères chacun.

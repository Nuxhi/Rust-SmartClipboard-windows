# rustyWeb

La page de téléchargement de rustyClipboard, faite avec [Astro](https://astro.build)
et React.

## Commandes

Il faut [Node.js](https://nodejs.org). À lancer depuis ce dossier :

```powershell
npm install      # la première fois
npm run dev      # voir le site pendant qu'on le modifie
npm run check    # vérifier les types
npm run build    # créer le site final dans dist/
```

## Mettre en ligne

Chaque `git push` sur la branche `web` publie le site sur
https://nuxhi.github.io/Rust-SmartClipboard-windows/ en une ou deux minutes.
L'avancement se voit dans l'onglet Actions du dépôt GitHub.

## Organisation

```
src/
├── site.ts               les liens et la version affichés
├── pages/index.astro     la page et ses textes
├── layouts/              l'en-tête HTML
├── styles/               les couleurs, les sections, la fenêtre de l'application
└── components/
    ├── Loader.tsx        l'écran de chargement (Faulty Terminal)
    ├── HeroTitle.tsx     le titre : le nom s'assemble, puis l'accroche
    ├── CursorLayer.tsx   le curseur : caractères sur l'accueil, essaim, rien au pied de page
    ├── AsciiField.tsx    les caractères (ASCII Field, de Cursor Lab)
    ├── Features.tsx      les onglets des fonctionnalités
    ├── FeatureDemos.tsx  leurs démonstrations
    ├── ThemeScroll.tsx   le défilement thème clair puis sombre
    ├── AppWindow.tsx     l'interface de l'application, redessinée
    └── reactbits/        les effets de React Bits
```

Icônes : [Reicon](https://reicon.dev). Effets : [React Bits](https://reactbits.dev),
[Cursor Lab](https://cursor-lab-ui.vercel.app) et [Vengence UI](https://www.vengenceui.com).

Le logo « Made with Slint » n’est pas obligatoire ici tant que la page « À propos »
de l’application l’affiche : la licence gratuite de Slint demande l’un ou l’autre.

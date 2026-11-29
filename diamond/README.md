# Truck & Coach Hub Diamond

**Diamond** est la future version de Truck & Coach Hub, construite **en parallèle** de la version classique (Electron), fonctionnalité par fonctionnalité, en **Tauri 2 / Rust**. Elle vit uniquement sur la branche `diamond`, dans ce dossier.

- **Numéro actuel : Diamond 0.5** (carte de secours, Marketplace dans le menu, reprise de l'historique). Diamond 0.4 : mise à jour automatique depuis GitHub Releases, comme la bêta. Diamond 0.3 : une seule carte, celle du jeu, et page Carte allégée. Diamond 0.2 : toutes les fonctionnalités regroupées, sauf l'édition de sauvegarde et la mise à jour automatique. Diamond 0.1 : prototype.
- **Tableau de bord jusqu'à la 1.0** (refonte, audits, fonctionnalités, avancement par lot) : `TABLEAU-DE-BORD.md`.
- **Inventaire complet** (chaque fonctionnalité, son équivalent Rust / Tauri, son état) : `INVENTAIRE.md`.
- **Numérotation** : propre à Diamond, jamais celle de la version classique. Une étape hebdomadaire = un numéro : Diamond 0.1, 0.2, 0.3… Numéro technique dans `Cargo.toml`, `package.json` et `coquille/tauri.conf.json` (`0.5.0` → affiché « Diamond 0.5 »).
- **Notes de version** : `NOTES-VERSION.md` (jamais dans `app/data/notes-version.js`).
- **Compte rendu et feuille de route** : `RAPPORT.md`.
- **Identité séparée** : nom « Truck & Coach Hub Diamond », identifiant `fr.telemetrie.entreprise.diamond`, dossier de données à part (Windows : `%APPDATA%\fr.telemetrie.entreprise.diamond`). Diamond ne lit ni n'écrit les données de la version officielle ou de la bêta.

## Arborescence

```
diamond/
├── Cargo.toml              espace de travail Rust : tout se compile d'un bloc
├── package.json            outil de construction Tauri (npm run build / npm test)
├── INVENTAIRE.md           toutes les fonctionnalités classiques → Diamond
├── coquille/               l'appli Tauri elle-même, volontairement FINE (≈ 1 000 lignes, aucun fichier > 300)
│   ├── src/main.rs         démarrage, fenêtres, plugins officiels, liste des commandes
│   ├── src/noyau.rs        état partagé (une instance de chaque fonctionnalité)
│   ├── src/boucles.rs      travaux d'arrière-plan (HUD, jeu détecté, accent, Discord)
│   ├── src/hud.rs          fenêtre du HUD par-dessus le jeu
│   ├── src/commandes/      une commande de 2-3 lignes par fonction du contrat
│   ├── src/pont.js         recrée window.tel (le contrat) au-dessus des commandes Rust
│   ├── capabilities/       principale.json (ses commandes) · hud.json (AUCUNE commande)
│   ├── tauri.conf.json     nom, identifiant, CSP stricte, installateur, ressources
│   └── tauri.windows.conf.json   Node fourni à côté du programme (carte et mods)
├── fonctionnalites/        UNE fonctionnalité = UN dossier = une bibliothèque Rust sans Tauri
│   ├── telemetrie/  parametres/  hud/  jeu/  mises-a-jour/
│   ├── atelier/  steam/  discord/  acces/
│   ├── carte/              hôte de la carte (le code GPL reste en Node, à part) ; ecran/ = page Carte propre à Diamond
│   └── mods/               hôte de l'analyse des mods (idem)
├── launcher/             programme à part : les trois versions et leur test de vitesse (voir son LISEZ-MOI)
└── gpl/relais.cjs          petit relais Node vers le serveur de carte GPL
```
Chaque dossier de `fonctionnalites/` contient :

- **sa logique** : `src/lib.rs`, une petite bibliothèque Rust **sans Tauri** ;
- **ses tests** : en bas du même fichier (`cargo test`) ;
- **sa partie d'écran** : pour l'instant, l'interface existante (`app/fonctionnalites/<nom>/`) est chargée telle quelle ; elle rejoindra le dossier de la fonctionnalité quand celle-ci sera réécrite pour Diamond (dossier `ecran/`).

Reste à faire (voir `RAPPORT.md`) : édition de sauvegarde (`atelier.apply`), signature des mises à jour, essais sous Windows avec le vrai jeu.

**Mise à jour automatique** : à chaque Release Diamond, le workflow joint `diamond-latest.json` (version, fichier, taille, empreinte SHA-256). Diamond lit la liste des Releases du dépôt, ne garde que les étiquettes `vX.Y.Z-diamond.N`, télécharge l'installateur, vérifie taille et empreinte, puis lance l'installateur en silencieux (`/S /UPDATE /R`). Le workflow refuse de publier si le numéro de l'étiquette n'est pas celui du programme construit.

## Les règles

1. **Une fonctionnalité = un dossier.** Rien de transversal dans la coquille : elle ne fait que brancher (une commande Tauri de 2-3 lignes par fonction du contrat).
2. **Pas de fichier géant.** Un fichier qui dépasse ~300 lignes se découpe.
3. **Le contrat ne change pas.** L'interface ne connaît que `window.tel` (voir `CONTRAT-NOYAU.md` à la racine du dépôt). Diamond le respecte à l'identique ; une fonction pas encore portée répond « Pas encore disponible dans Diamond. » sans planter.
4. **Le code GPL reste isolé.** La carte (`tch-map/`, issue de TruckSim Maps) et l'analyse des mods (`tch-mods/`) restent des **programmes séparés** qui parlent à l'appli par messages. Ils ne sont jamais compilés dans le cœur. Leur place dans Diamond : `gpl/`.
5. **Un cœur Rust réutilisable.** Les bibliothèques de `fonctionnalites/` ne dépendent pas de Tauri. Plus tard, la version classique pourra les utiliser telles quelles depuis Node/Electron grâce à **napi-rs** (un petit module natif), ce qui évite d'écrire deux fois la même logique.
6. **Sécurité dès le départ.** Chaque fenêtre ne reçoit que les commandes dont elle a besoin (`capabilities/`) ; aucune permission « système » (fichiers, shell, commandes) ; CSP stricte (aucun script en ligne) ; navigation limitée aux pages de l'appli ; jamais de chemin ou d'adresse libre venant de l'interface. Les points du `TABLEAU-DE-BORD.md` ne doivent pas être reproduits (écriture atomique, pas de commande construite à partir de texte, etc.).

## Construire et lancer

Prérequis : Rust stable, Node 22. Sous Linux, les paquets WebKitGTK de Tauri (`libwebkit2gtk-4.1-dev` …).

```
cd diamond
npm ci
npm test                    # tests des fonctionnalités
npx tauri dev               # lancer en mode développement
npm run build -- --bundles nsis   # installateur Windows (sous Windows)
```

Le workflow `.github/workflows/diamond.yml` construit l'installeur Windows à chaque push sur la branche `diamond` et le garde comme **artefact** (onglet Actions).

**Release (téléchargement direct)** : seulement sur décision de Charles. Onglet Actions → « Diamond (prototype) » → « Run workflow » → branche `diamond`, cocher « Publier », garder ou changer l'étiquette `vX.Y.Z-diamond.N` (ex. `v0.5.0-diamond.1`). Pousser une étiquette de ce format marche aussi. Le workflow publie alors une **pré-version** « Truck & Coach Hub Diamond X.Y (prototype) » avec l'installateur, jamais marquée « dernière version ». Le mot `diamond` dans l'étiquette est indispensable : c'est lui qui empêche la bêta (canal `beta`) de prendre Diamond pour une mise à jour ; l'officielle ne lit que la « dernière version », jamais les pré-versions.

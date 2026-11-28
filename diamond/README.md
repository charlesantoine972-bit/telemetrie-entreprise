# Truck & Coach Hub Diamond

**Diamond** est la future version de Truck & Coach Hub, construite **en parallèle** de la version classique (Electron), fonctionnalité par fonctionnalité, en **Tauri 2 / Rust**. Elle vit uniquement sur la branche `diamond`, dans ce dossier.

- **Numéro actuel : Diamond 0.1** (étape 1 : architecture + prototype qui démarre).
- **Numérotation** : propre à Diamond, jamais celle de la version classique. Une étape hebdomadaire = un numéro : Diamond 0.1, 0.2, 0.3… Numéro technique dans `Cargo.toml` et `coquille/tauri.conf.json` (`0.1.0` → affiché « Diamond 0.1 »).
- **Notes de version** : `NOTES-VERSION.md` (jamais dans `app/data/notes-version.js`).
- **Compte rendu et feuille de route** : `RAPPORT.md`.
- **Identité séparée** : nom « Truck & Coach Hub Diamond », identifiant `fr.telemetrie.entreprise.diamond`, dossier de données à part (Windows : `%APPDATA%\fr.telemetrie.entreprise.diamond`). Diamond ne lit ni n'écrit les données de la version officielle ou de la bêta.

## Arborescence

```
diamond/
├── Cargo.toml              espace de travail Rust : tout se compile d'un bloc
├── package.json            outil de construction Tauri (npm run build / npm test)
├── coquille/               l'appli Tauri elle-même, volontairement FINE
│   ├── src/main.rs         branche les fonctionnalités, ouvre la fenêtre (≈ 60 lignes)
│   ├── src/pont.js         recrée window.tel (le contrat) au-dessus des commandes Rust
│   ├── capabilities/       permissions accordées à chaque fenêtre (le strict minimum)
│   ├── tauri.conf.json     nom, identifiant, CSP stricte, installateur
│   └── icons/
├── fonctionnalites/        UNE fonctionnalité = UN dossier
│   ├── telemetrie/         réception du plugin du jeu (UDP) → snapshot()
│   ├── parametres/         lecture des réglages → getSettings()
│   ├── hud/                données du bandeau par-dessus le jeu (fenêtre à l'étape suivante)
│   └── mises-a-jour/       numéro de version → updateStatus()
└── gpl/                    réservé au code GPL-3 (carte, analyse des mods)
```

Chaque dossier de `fonctionnalites/` contient :

- **sa logique** : `src/lib.rs`, une petite bibliothèque Rust **sans Tauri** ;
- **ses tests** : en bas du même fichier (`cargo test`) ;
- **sa partie d'écran** : pour l'instant, l'interface existante (`app/fonctionnalites/<nom>/`) est chargée telle quelle ; elle rejoindra le dossier de la fonctionnalité quand celle-ci sera réécrite pour Diamond (dossier `ecran/`).

Fonctionnalités à venir (une par étape, voir l'ordre dans `RAPPORT.md`) : accueil et choix du jeu, plugin du jeu, news, compte et accès, notes de version, feuille de route, entreprise, atelier (profils, sauvegardes, outils, éditeur), installateur et mises à jour, marketplace, mods (GPL), carte (GPL).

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

**Release (téléchargement direct)** : seulement sur décision de Charles. Onglet Actions → « Diamond (prototype) » → « Run workflow » → branche `diamond`, cocher « Publier », garder ou changer l'étiquette `vX.Y.Z-diamond.N` (ex. `v0.1.0-diamond.1`). Pousser une étiquette de ce format marche aussi. Le workflow publie alors une **pré-version** « Truck & Coach Hub Diamond X.Y (prototype) » avec l'installateur, jamais marquée « dernière version ». Le mot `diamond` dans l'étiquette est indispensable : c'est lui qui empêche la bêta (canal `beta`) de prendre Diamond pour une mise à jour ; l'officielle ne lit que la « dernière version », jamais les pré-versions.

# Truck & Coach Hub Diamond

**Diamond** est la future version de Truck & Coach Hub, construite **en parallèle** de la version classique (Electron), fonctionnalité par fonctionnalité, en **Tauri 2 / Rust**. Elle vit uniquement sur la branche `diamond`, dans ce dossier.

- **Numéro actuel : Diamond 1.0** (1er décembre 2026). Elle regroupe les préversions 0.1 à 0.7 (28 novembre – 1er décembre). Retouches : 1.0.1, 1.0.2… ; prochaine étape : Diamond 1.1. Historique : `NOTES-VERSION.md`.
- **Tableau de bord jusqu'à la 1.0** (refonte, audits, fonctionnalités, avancement par lot) : `TABLEAU-DE-BORD.md`.
- **Inventaire complet** (chaque fonctionnalité, son équivalent Rust / Tauri, son état) : `INVENTAIRE.md`.
- **Numérotation** : propre à Diamond, jamais celle de la version classique. Une étape hebdomadaire = un numéro : Diamond 0.1, 0.2, 0.3… Numéro technique dans `Cargo.toml`, `package.json` et `coquille/tauri.conf.json` (`0.5.0` → affiché « Diamond 0.5 »).
- **Notes de version** : `NOTES-VERSION.md` (jamais dans `app/data/notes-version.js`).
- **Compte rendu et feuille de route** : `RAPPORT.md`.
- **Identité séparée** : nom « Truck & Coach Hub Diamond », identifiant `fr.telemetrie.entreprise.diamond`, dossier de données à part (Windows : `%APPDATA%\fr.telemetrie.entreprise.diamond`). Diamond ne lit ni n'écrit les données de la version officielle ou de la bêta.

## Détail de l'application

Diamond fait tout ce que fait la version classique de Truck & Coach Hub, plus ce qui est propre à Diamond (marqué **[Diamond]**). Tout fonctionne sur le PC du joueur : aucune donnée n'est envoyée à un serveur du Hub (il n'y en a pas encore).

### Démarrage et navigation

- **Écran de choix du jeu** : Euro Truck Simulator 2 ou American Truck Simulator, avec l'état de chaque jeu (« Jeu en cours », profils trouvés ou non), les nouveautés de la version. Le bouton du pseudo est masqué jusqu'à la page Profil (elle viendra avec le serveur).
- **Barre globale** (à gauche, en anglais, choix de Charles) : Game, News, Market, Map, Settings, Support.
- **Espaces** (liste ouverte par le titre ▾ en haut du menu, ex. « ESPACE ETS2 » ; en menu réduit, l'icône du haut) : **Espace ETS2** / **Espace ATS** selon le jeu (en jeu, Entreprise, Feuille de route, Modes de jeu), **Santé de la partie** (gestion, en solo ; toujours visible) et **Éditeur de partie** (triche, en solo ; affiché par le réglage « Éditeur de partie » de Settings → Interface, par jeu, et masqué par le Mode réaliste). En bas de la liste : « Changer de jeu » et « Paramètres du jeu ». **[Diamond]** La Marketplace est seulement dans la barre globale (Market), ni dans la liste des espaces ni dans le menu de l'espace du jeu.
- **Groupe « Général »** du menu (ex-« En jeu ») : Accueil, Carte, HUD, Modes de jeu **[Diamond]**.
- Menu réductible, recherche dans les paramètres, raccourci Alt + ← pour revenir, fil d'Ariane.

### Hub — Général

- **Accueil** : état du jeu, du plugin, des mises à jour et du HUD ; bouton « Lancer » (par Steam, après vérification du plugin) ; liens TruckersMP, Trucky, TrucksBook, HaulMP, dossier des mods ; mission en cours ; dernier trajet avec son **débrief** **[Diamond]** ; résumé de l'entreprise ; guide de démarrage.
- **Carte** : **[Diamond]** une seule carte, tirée des fichiers du jeu du joueur et de ses DLC (programme GPL séparé), avec la trace du camion, la destination, la distance restante (GPS) et le temps restant. Si elle ne peut pas démarrer, l'ancienne carte revient en secours et la raison est affichée.
- **HUD** : bandeau par-dessus le jeu (fenêtre transparente, la souris passe au travers), profils camion et car, styles, position, opacité, taille, blocs à afficher, aperçu dans l'appli.
- **Modes de jeu** **[Diamond]** : réglés séparément pour ETS2 et ATS, sans jamais modifier la sauvegarde.
  - **Mode réaliste** : l'espace **Éditeur de partie** est masqué en entier (retiré de la liste des espaces, retour à Santé de la partie → Sauvegardes si on y était) ; Santé de la partie reste disponible. Les cadenas (Réparer, Carburant, Argent, XP, Compétences) restent en sécurité : outils grisés et refus à l'envoi.
  - **Chronotachygraphe** (temps du jeu) : 4 h 30 de conduite continue, pause de 45 min, 9 h par jour, repos journalier ; alertes 15 min avant, infractions notées.
  - **Usure de la batterie** (modèle de l'appli) : usure au km et à chaque démarrage, batterie neuve quand le moteur est réparé.

### Hub — Entreprise

- **Vue d'ensemble, Flotte & chauffeurs, Garages, Finances** : lus dans la dernière sauvegarde du profil (argent, prêts, camions, remorques, usure, garages), avec les missions terminées.
- **Feuille de route** :
  - **Trajets** : historique camion et car, détail de chaque trajet (parcours, arrêts, dépenses, revenu, solde, débrief **[Diamond]**).
  - **Calendrier**, **Rapport de la semaine**, **Rapport du mois**.
  - **Dépenses** : péages, ferries, trains, amendes, pénalités, filtrés par mission, période et type ; bloc **Rentabilité** **[Diamond]** (bénéfice, revenu et frais au km, consommation, amendes par type et par lieu — le jeu ne donnant pas le pays, l'appli affiche la ville la plus proche). Le prix du carburant et des réparations n'est pas compté : le jeu ne le donne pas.
- **Suivi de flotte** (ex-Télémétrie) : mission en direct, camion ou car (bascule automatique), kilomètres chargés et à vide, carburant, usure, vitesse et limitations. S'ouvre tout seul au lancement du jeu (réglable).
- **Débrief de fin de mission** **[Diamond]** : note de conduite de A à E (excès de vitesse, dégâts de la cargaison, amendes), bénéfice, trajet et durée, annoncé à la livraison.

### Santé de la partie et Éditeur de partie (solo, jeu fermé)

Les anciens Truck & Coach Tools, en deux espaces de la liste des espaces (même nom pour ETS2 et ATS). Un seul choix de profil et de sauvegarde (barre flottante), partagé par les deux.

**Santé de la partie** (gestion, toujours disponible, même en Mode réaliste) :

- **Sauvegardes** : liste des profils (locaux et Steam Cloud), analyse des sauvegardes abîmées, copies de secours, restauration, duplication, suppression (après copie).
- **Mods** : analyse des mods (à vérifier, doublons, utilisés par la sauvegarde) — programme GPL séparé.
- **Jeu** : console de développement, convoi à 128 joueurs, caméras.
- **Profil** : bilan de la sauvegarde (finances, flotte, alertes ; lecture seule), nom du profil et de l'entreprise, copie des réglages du jeu entre profils.

**Éditeur de partie** (triche ; affiché par le réglage « Éditeur de partie » de Settings → Interface, masqué en entier par le Mode réaliste) :

- **Carrière** : argent, XP et compétences camion ; villes visitées, concessionnaires, agences, garages.
- **Camions** : réparer, carburant (jusqu'au réservoir « géant »), kilométrage, plaque (texte et couleur), changer de camion, moteur et boîte, retirer le badge, téléportation (positions Alt+F12).
- **Remorques** : poids de la cargaison, poids à vide, autoriser partout, réparer, plaque, changer de remorque.
- **Coach Tools** (« Road Trip Tools » pour ATS) : XP et compétences car, arrêts de bus, réparer, carburant, kilométrage, plaque du car.

- **[Diamond]** La modification des sauvegardes écrit le même texte que la version classique (comparé automatiquement), vérifie chaque nombre avant d'écrire, fait une copie « Avant modification » puis écrit de façon atomique.

### Marketplace (aperçu)

Découvrir, À la une & news, Mes contenus, Mises à jour, Créer une livrée. Les contenus sont marqués « À venir » : rien ne s'installe encore.

### Settings (Paramètres)

Une seule entrée, rangée en dossiers : **Compte**, **Appli** (Général, Interface, Accessibilité…), **Jeu** (Jeu & plugin, Conduite, HUD, réglés par jeu), **Liens** (Steam, Discord), **Données** (Mises à jour, notes de version), **Aide**.

- Fonctionnels : ouverture automatique du Suivi de flotte, unités, thème (clair, sombre, système), couleur d'accent, zoom, contraste renforcé, modes daltonisme (rouge-vert, bleu-jaune, avec formes en plus de la couleur), réduction des animations, menu réduit, pages en préparation, plugin du jeu (vérifier, réinstaller, choisir le dossier), limitations de vitesse et seuil « course », profil camion / car, Steam (SteamID64, clé Web API chiffrée), Discord Rich Presence, mises à jour automatiques **[Diamond]** (canal Diamond séparé, empreinte SHA-256 vérifiée).
- **Options locales** **[Diamond]** (`app/fonctionnalites/parametres/locaux/`, cœur `fonctionnalites/parametres-locaux/`) : Notifications (système, bandeau du HUD, ne pas déranger, sons d'alerte), Raccourcis clavier (dans l'appli et en jeu), Langue & région (formats), Audio (sons, voix, sortie), Gestion (profil suivi, copies gardées, place utilisée, nettoyage), Données & confidentialité (tailles, export / import, copies automatiques, restauration), Avancé (journal, rapport de diagnostic, test de connexion), préférences de mise à jour. Une partie marche aussi dans la version classique ; le reste y est grisé avec la raison.
- **« Bientôt »** (contrôles visibles mais inactifs) : les options de **Compte** (connexion Steam, pseudo public, rang), qui attendent le futur serveur, et quelques options marquées dans leur page (traductions, monnaie, effacement complet, télémétrie anonyme, mode développeur).

### Intégrations

Plugin du jeu (DLL installée automatiquement), News Steam, profil Steam, Discord Rich Presence, TruckersMP (VTC du joueur), reprise au premier lancement de l'historique de la bêta (ou de la version normale) **[Diamond]**.

### Launcher **[Diamond]**

Programme à part et portable (`Truck-and-Coach-Hub-Launcher.exe`) : trouve les trois versions installées (officielle, bêta, Diamond), les lance, et les compare par un test de vitesse (fenêtre prête, mémoire, processeur, place sur le disque), en mode visible ou réduit. Voir `launcher/LISEZ-MOI.md`.

### Accessibilité

WCAG 2.2 AA visé : contrastes vérifiés automatiquement (couleurs et pages réelles), navigation au clavier, focus visible, annonces pour les lecteurs d'écran, cibles de 24 px au moins, fenêtres de confirmation qui bloquent le reste.

## État du projet : audit et tableau de bord

Le 29 novembre 2026, deux audits ont été faits : un test complet de l'appli (QA) et une revue interface / direction artistique / accessibilité. Leurs points, avec les fonctionnalités décidées avec Charles, forment le chemin jusqu'à Diamond 1.0 puis **1.1**, suivi dans **`TABLEAU-DE-BORD.md`** (une case par point, cochée avec le lot qui l'a fait).

| Lot | Contenu | État |
|---|---|---|
| 1 | Tableau de bord, notes regroupées | fait |
| 2 | Corrections du test (QA) | fait |
| 3 | Accessibilité | fait |
| 4 | Paramètres réunis, composants communs, accroches Diamond | fait |
| 5 | Modification des sauvegardes | fait |
| 6 | Modes de jeu et Mode réaliste | fait |
| 7 | Rentabilité et débrief de fin de mission | fait |
| 8 | Direction artistique unifiée, styles en tokens, launcher (Diamond 1.1) | à faire |
| 9 | Contrôle final de toutes les pages (Diamond 1.1) | à faire |

**À vérifier avec le vrai jeu** : seuils du Mode réaliste, carburant d'un trajet, modification d'une vraie sauvegarde (`node tools/edition-reference.cjs --sauvegarde …` puis le test `vraie_sauvegarde`), côtes de la carte.

**Plus tard** : options « Bientôt » des paramètres, compte en ligne (serveur avec connexion Steam), mises à jour signées, pays des amendes lu dans les fichiers du jeu.

Autres documents : `INVENTAIRE.md` (chaque fonctionnalité de la version classique et son équivalent Diamond), `RAPPORT.md` (compte rendu et mesures), `NOTES-VERSION.md` (versions), `../CONTRAT-NOYAU.md` (les fonctions `window.tel` entre l'interface et le cœur), `../REFERENTIEL-UI.md` (règles d'interface et glossaire).

## Pour travailler sur Diamond

- Branche `diamond` seulement ; rien sur `main` ni `beta`.
- L'interface est partagée avec la version classique (`../app/`) : ce qui est propre à Diamond passe par les accroches (`html[data-edition="diamond"]`, classe `.seulement-diamond`, événements `tch:*`) ou par `fonctionnalites/*/ecran/`.
- Tests : `cargo test --workspace` (dans `diamond/`) et `npm test` (à la racine : vérifications, parcours des pages, contrastes). Un lot = un commit, tests verts.
- Ne changer que ce qui est demandé : pas de modification de l'existant sans l'accord de Charles.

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

Reste à faire : voir « État du projet » plus haut et `TABLEAU-DE-BORD.md`.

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

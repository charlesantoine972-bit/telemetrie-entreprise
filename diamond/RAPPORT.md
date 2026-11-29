# Rapport — Diamond, étape 1 (Diamond 0.1)

Date : 28 novembre 2026. Branche `diamond`, créée depuis `beta` (commit `65eed51`, « 0.12.0.5 bêta 5 »). Rien n'a été touché hors de `diamond/` et de `.github/workflows/diamond.yml`.

## En bref

- ✅ **Le prototype compile et démarre** (Linux, sous `xvfb-run`/Xvfb) avec **Tauri 2.13.0**, dernière version stable de Tauri 2 (crates.io et page des versions du site officiel ; la 3.0 n'existe qu'en alpha).
- ✅ Il charge **l'interface existante telle quelle** (`app/index.html`) : écran d'accueil identique, version affichée « Diamond 0.1 » (`captures/etape1-accueil.png`).
- ✅ **La télémétrie vit en Rust** : avec le simulateur (`tools/simulateur.js`), la page Télémétrie s'ouvre toute seule, affiche « Euro Truck Simulator 2 · connecté », la vitesse, la limitation, le carburant (`captures/etape1-telemetrie.png`). L'aperçu du HUD utilise les mêmes données.
- ✅ **3 fonctions du pont branchées sur Rust** : `getSettings`, `snapshot`, `updateStatus`. Les **75 autres** répondent « Pas encore disponible dans Diamond. » sans planter.
- ✅ **12 tests Rust**, tous réussis (`cargo test --workspace`).
- ⚠ **Gain mémoire / démarrage : pas démontré sous Linux** (voir les mesures : le moteur web de Linux n'est pas celui de Windows).
- ✅ **Sous Windows** (workflow, run n° 1) : Diamond démarre et occupe **363 Mo** (7 processus, WebView2 compris) 15 s après le lancement ; **installateur ≈ 2 Mo**. La même mesure de la version Electron sous Windows reste à faire pour comparer.
- ✅ **Gain de taille très net** : programme Diamond **4,5 Mo**, contre **274 Mo** pour le moteur Electron seul.

## Ce qui marche

| Élément | État |
|---|---|
| Nom, identifiant, données | « Truck & Coach Hub Diamond », `fr.telemetrie.entreprise.diamond`, dossier de données séparé (ne lit pas celui de l'officielle ni de la bêta) |
| Interface | `app/` chargée sans modification ; numéro « Diamond 0.1 » affiché partout où l'appli affiche sa version |
| `getSettings()` | Lit `reglages.json` du dossier Diamond, complète avec les défauts, réglages par jeu ETS2 / ATS. Lecture seule ; fichier abîmé jamais écrasé (leçon G5) |
| `snapshot()` | Réception UDP `127.0.0.1:47311` dans un fil séparé ; connecté / déconnecté (3 s), état en direct, camion / car, seuils de vitesse |
| `updateStatus()` | `{state: 'dev', current: 'Diamond 0.1'}` |
| Autres fonctions | Réponse neutre `{ok: false, error: 'Pas encore disponible dans Diamond.'}` (ou liste vide / `null` quand l'interface attend cette forme) ; abonnements (`on…`) sans effet |
| Sécurité | Les 3 commandes sont déclarées dans `build.rs` et accordées **uniquement** à la fenêtre `principale` (`capabilities/principale.json`) ; **aucune** permission système (pas de fichiers, pas de shell, pas de commande, pas d'ouverture de lien) ; CSP stricte (`script-src 'self'`, pas de script en ligne, pas d'iframe, pas de connexion réseau sauf le pont) ; prototypes figés ; navigation limitée aux pages de l'appli ; `window.tel` figé et non remplaçable ; pont injecté dans la page principale seulement (pas dans les iframes) |
| Workflow | `.github/workflows/diamond.yml` : seulement sur `diamond`, tests + installateur Windows (NSIS) + mesure mémoire, gardés en **artefact** 30 jours. Aucune Release, permission `contents: read` |

## Ce qui ne marche pas encore (connu)

- **Mission en cours** : vide (« Aucune livraison en cours ») : le calcul de la mission (`gameMission`, `coach.js`) n'est pas encore porté. Pas de comptage des kilomètres, pas d'historique, pas de « Aujourd'hui ».
- **Réglages** : on ne peut rien enregistrer (les boutons de réglages répondent « pas encore disponible »).
- **HUD par-dessus le jeu** : la fenêtre transparente n'existe pas encore (seulement l'aperçu dans l'appli).
- **Carte, mods, atelier, news, compte, mises à jour** : pas encore disponibles.
- **Page Outils de l'Atelier** : quelques boutons utilisent du code « en ligne » (`onclick="…"` dans `app/fonctionnalites/outils/outils.js`), bloqué par la CSP stricte de Diamond. À réécrire avec `addEventListener` quand l'Atelier arrivera (c'est aussi plus sûr pour la version classique).
- **Port UDP partagé** : la version classique ouvre le port avec « réutilisation d'adresse » ; Diamond non. Les deux en même temps : Diamond affiche une erreur de port. Acceptable pour un prototype.
- **Installateur Windows** : construit par le workflow mais pas testé à la main ; pas signé ; pas de mise à jour automatique.

## Mesures : Electron (bêta) contre Diamond

Mêmes conditions : Linux, écran virtuel Xvfb 1440×900, aucun GPU (rendu logiciel), données vierges, même écran d'accueil (choix du jeu). 3 lancements chacun, valeur médiane. Démarrage = temps jusqu'à ce que l'écran atteigne son image finale (capture toutes les 100 ms). Mémoire = somme de tous les processus de l'appli, 15 s après le lancement. RSS compte deux fois la mémoire partagée ; PSS la répartit (plus juste).

| | Electron 45.5 (bêta 5) | Diamond 0.1 (WebKitGTK) | Diamond 0.1 sans composition GPU |
|---|---|---|---|
| Démarrage jusqu'à l'écran d'accueil | **1,1 s** | 1,9 s | non mesurable (écran repeint en continu) |
| Processus | 6 | 3 | 3 |
| Mémoire RSS | 705 Mo | 595 Mo (−16 %) | **401 Mo (−43 %)** |
| Mémoire PSS | **345 Mo** | 432 Mo (+25 %) | **252 Mo (−27 %)** |
| Taille du programme | 274 Mo (moteur Electron) + l'appli | **4,5 Mo** (tout compris, interface incluse) | idem |

Détail Diamond : programme 165 Mo RSS, processus web 385 Mo, processus réseau 47 Mo.

**Comment lire ces chiffres.** Sous Linux, Tauri utilise **WebKitGTK**, qui, sans carte graphique, émule l'accélération 3D en logiciel : c'est ce qui coûte cher (le même Diamond sans cette émulation tombe à 401 Mo). Sous **Windows**, Tauri utilise **WebView2** (le moteur d'Edge, déjà installé et partagé avec le système), donc ni le démarrage ni la mémoire ne se comparent à ces chiffres Linux. Conclusion honnête : **sous Linux, Diamond n'est pas plus rapide à démarrer et pas clairement plus léger** ; le gain certain aujourd'hui est la **taille** (≈ 60 fois plus petit). Le chiffre qui compte pour les joueurs (Windows) est mesuré par le workflow : **363 Mo de mémoire (working set, 7 processus dont WebView2) au premier run** (fichier `mesure-windows.txt` de l'artefact). Il manque encore le même chiffre pour la version Electron sous Windows, mesuré de la même façon, pour conclure.

## Nombre de lignes

| | Diamond 0.1 | Équivalent classique |
|---|---|---|
| Coquille + pont | 97 (`main.rs` 56, `pont.js` 41) | 879 (`main.js` 794, `preload.js` 85), qui couvrent les 78 fonctions |
| Télémétrie | 110 (+ 80 de tests) | 451 (`src/telemetry.js`) + 153 (`src/coach.js`), qui font beaucoup plus (km, missions, historique) |
| Paramètres | 78 (+ 50 de tests) | 156 (`src/settings.js`) + 66 (`src/game-settings.js`) + ≈ 60 dans `main.js` (lecture **et** écriture) |
| HUD (logique) | 30 (+ 25 de tests) | ≈ 50 dans `main.js` |
| Version | 17 | ≈ 5 dans `main.js` |
| Configuration (Cargo, Tauri, droits) | ≈ 120 | `package.json` ≈ 90 |

Ce n'est pas encore une comparaison « à fonctions égales » : Diamond n'en fait qu'une petite partie. Ce qui compte : **aucun fichier ne dépasse 200 lignes**, la coquille reste minuscule, et chaque fonctionnalité a ses tests à côté.

## Feuille de route

### Ordre conseillé de migration (une étape par semaine, du plus simple au plus dur)

| Étape | Numéro | Fonctionnalité | Fonctions du pont |
|---|---|---|---|
| 2 | Diamond 0.2 | **Paramètres complets** (enregistrer, changer de jeu) | `setSettings` (vérifications S9 + écriture atomique G12), `setGame`, `setGameKey`, `copyGameSettings`, `onSettingsChanged`, `systemAccent`, `onSystemAccent` |
| 3 | 0.3 | **Télémétrie complète** | `snapshot` complet (missions, car / `coach.js`, km, session), `journal`, `telemetryCapabilities`, historique `donnees.json` protégé (G5) |
| 4 | 0.4 | **HUD par-dessus le jeu** | `onHud`, `testHud` ; fenêtre transparente avec **sa propre permission** (seulement `onHud`) |
| 5 | 0.5 | **Plugin du jeu et lancement** | `pluginStatus`, `installPlugin`, `chooseGameFolder`, `launchGame`, `openLink`, `gameContent` |
| 6 | 0.6 | **News, Steam, Discord** | `steamNews`, `steamProfile`, `integrationStatus`, `setSteamApiKey` / `clearSteamApiKey` (chiffrement Windows), `testDiscordPresence` |
| 7 | 0.7 | **Compte et accès** (aperçu local) | les 12 `acces.*` |
| 8 | 0.8 | **Installateur, mises à jour signées, canal Diamond** | `updateStatus` complet, `checkUpdate`, `downloadUpdate`, `installUpdate` |
| 9 | 0.9 | **Atelier, lecture** | `atelier.status`, `profiles`, `deletedProfiles`, `editorInfo`, `slots`, `summary`, `analyze`, `consoleState`, `cams`, `convoy` |
| 10 | 0.10 | **Atelier, écriture** | `duplicate`, `backup`, `restore`, `deleteBackup`, `deleteProfile`, `purgeDeleted`, `openBackups`, `apply`, `setConsole`, `setConvoy`, `copyConfig` |
| 11 | 0.11 | **Mods** (GPL, programme séparé) | `mods.analyser`, `mods.ouvrir`, `mods.onProgression` |
| 12 | 0.12 | **Carte** (GPL, programme séparé), en dernier | `tchMap.*`, `map.*` |

### Les 78 fonctions de `window.tel` par difficulté

**Faciles (25)** : lecture en mémoire ou réglage simple, rien dans les fichiers du jeu.
`getSettings` ✅, `updateStatus` ✅ (partiel), `snapshot` ✅ (partiel), `journal`, `setSettings`, `setGame`, `setGameKey`, `copyGameSettings`, `onSettingsChanged`, `systemAccent`, `onSystemAccent`, `telemetryCapabilities`, `testHud`, `onHud`, `integrationStatus`, `openLink`, `acces.info`, `map.info`, `map.history`, `map.cache`, `tchMap.visible`, `tchMap.theme`, `tchMap.annuler`, `tchMap.onProgression`, `mods.onProgression`.

**Moyennes (36)** : réseau, fenêtres de Windows, petits fichiers de réglages du jeu, chiffrement de Windows.
`steamNews`, `steamProfile`, `setSteamApiKey`, `clearSteamApiKey`, `testDiscordPresence`, `pluginStatus`, `installPlugin`, `chooseGameFolder`, `launchGame`, `gameContent`, `map.selectTileset`, `map.useLegacy`, `map.clearCache`, `acces.session`, `acces.ranks`, `acces.saveRank`, `acces.deleteRank`, `acces.keys`, `acces.createKeys`, `acces.revokeKey`, `acces.redeem`, `acces.previewAs`, `acces.reset`, `acces.vtc`, `atelier.status`, `atelier.profiles`, `atelier.deletedProfiles`, `atelier.purgeDeleted`, `atelier.deleteBackup`, `atelier.openBackups`, `atelier.consoleState`, `atelier.setConsole`, `atelier.cams`, `atelier.convoy`, `atelier.setConvoy`, `atelier.editorInfo`.

**Difficiles (17)** : sauvegardes du jeu (déchiffrement, réécriture), mise à jour de l'appli, programmes GPL séparés.
`atelier.duplicate`, `atelier.analyze`, `atelier.backup`, `atelier.restore`, `atelier.deleteProfile`, `atelier.slots`, `atelier.summary`, `atelier.apply`, `atelier.copyConfig`, `checkUpdate`, `downloadUpdate`, `installUpdate`, `mods.analyser`, `mods.ouvrir`, `tchMap.start`, `tchMap.jeuStatut`, `tchMap.preparer`.

### Ce qui reste en Node à côté, au début

- **La carte (`tch-map/`) et l'analyse des mods (`tch-mods/`)** : programmes GPL séparés, gardés en Node et lancés comme « programmes annexes » (sidecar) de Tauri, avec un Node fourni à part (≈ 30 à 70 Mo de plus, seulement le jour où ces fonctionnalités arrivent). Plus tard, éventuellement réécrits, mais toujours séparés du cœur.
- **L'outil de déchiffrement des sauvegardes** (`decrypt_truck`, déjà un programme externe) : reste un programme externe au début.
- **L'interface** (`app/`) : reste en HTML/JS, partagée par les deux versions. Chaque fonctionnalité pourra ensuite déplacer son écran dans `fonctionnalites/<nom>/ecran/`.
- **Le cœur partagé** : quand une fonctionnalité Rust est stable dans Diamond, la version classique peut l'utiliser via **napi-rs** (petit module natif chargé par Electron) au lieu de son code Node. À n'envisager qu'une fois 2 ou 3 fonctionnalités terminées.

### Installateur, mises à jour, canal Diamond

- **Installateur** : NSIS de Tauri, par utilisateur, nom et dossier « Truck and Coach Hub Diamond » : s'installe **à côté** de l'officielle et de la bêta sans les toucher. WebView2 est déjà présent sur Windows 10 et 11 (l'installateur Tauri l'installe sinon).
- **Mises à jour** : extension officielle `tauri-plugin-updater`, qui **vérifie une signature** avant d'installer (corrige l'équivalent de S7, où la version classique ne vérifie qu'une empreinte). Clé de signature gardée dans les secrets GitHub, jamais dans le dépôt.
- **Canal Diamond séparé** : un fichier de mise à jour à lui (ex. `diamond-latest.json`) dans des Releases marquées `diamond-v0.x` en pré-version, publiées **seulement sur décision de Charles**, pour que ni l'officielle ni la bêta ne puissent télécharger Diamond (et inversement : leçon G19). Jusqu'à l'étape 8 : artefacts de construction seulement, aucune Release.
- **Signature du programme** (certificat de code) : à prévoir avant toute diffusion large (sinon SmartScreen avertit).

## Recommandation pour l'étape 2

**Diamond 0.2 = Paramètres complets**, et rien d'autre : `setSettings` avec les mêmes vérifications que la version classique (S9) et l'écriture atomique (G12), `setGame`, `setGameKey`, `copyGameSettings`, `onSettingsChanged`, couleur d'accent de Windows. C'est la fonctionnalité la plus simple qui rend Diamond **utilisable au quotidien** (thème, unités, limites de vitesse enregistrés), et toutes les suivantes en dépendent. En même temps, petit ajout au workflow : **mesurer aussi la version Electron (bêta) sous Windows** de la même façon (même script, même durée), pour comparer avec les 363 Mo de Diamond et reporter le résultat dans la note Diamond 0.2. Si Diamond ne montre pas de gain net sous Windows, il faudra en parler avant d'aller plus loin.

## Étape 2 : avancement

Une ligne par lot terminé (tests `cargo test --workspace` et `npm test` verts avant chaque commit). Au démarrage d'une nouvelle session : reprendre au premier lot non coché.

- [x] Préparation (29 nov.) : branche `claude/beta-6` fusionnée dans `diamond` (l'interface chargée par Diamond est celle de la bêta 6) ; logique Rust des lots a à d écrite dans `fonctionnalites/` (paramètres, jeu, télémétrie, atelier, steam, discord, accès) : 172 tests.
- [x] Lot a (29 nov.) : paramètres complets (enregistrer S9 + G12, jeu actif, copie entre jeux, `onSettingsChanged`, accent Windows), liens connus, ouverture du dossier des mods (G16 corrigé), lancement du jeu, plugin du jeu (registre lu sans commande), inventaire du jeu, journal / Feuille de route. Notifications : rien à porter (page « bientôt » dans la version classique aussi).
- [x] Lot b (29 nov.) : télémétrie complète (missions camion / car / car_job, km, session, historique `donnees.json` protégé G5 + G12, journal bêta 6, diagnostic), sortie identique au JS sur 5 003 paquets du simulateur ; HUD par-dessus le jeu dans sa propre fenêtre, qui n'a accès à AUCUNE commande (S3 corrigé).
- [x] Lot c (29 nov.) : Atelier (10 lectures + 9 opérations sur les profils, déchiffrement par la bibliothèque DecryptTruck : plus de programme externe), espace Entreprise (lit `atelier.summary`). `atelier.apply` (édition de sauvegarde) reste à faire.
- [x] Lot d (29 nov.) : news Steam, profil Steam (clé chiffrée DPAPI, S20 et S22 corrigés), Discord Rich Presence (protocole écrit en Rust, limites de temps), TruckersMP (VTC) et aperçu local des accès. 57 commandes branchées dans la coquille, 209 tests.

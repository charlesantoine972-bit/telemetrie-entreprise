# Launcher et test de vitesse (29 novembre 2026, demande de Charles)

Pour savoir si Rust apporte un gain réel, sur le PC de Charles et pas seulement sur la machine de GitHub : `launcher/` (programme portable, un seul exe) + `fonctionnalites/banc` (logique testée). Il trouve les trois versions installées, les ouvre, et les compare : démarrage (apparition de la fenêtre, Windows), mémoire après 15 s, processeur au repos (5–15 s), taille sur le disque ; médianes, écart Diamond / Electron. Essai sous Linux (Xvfb) : mémoire 600 Mo (Diamond) contre 625 Mo (Electron), processeur plus élevé pour Diamond sous Linux (WebKitGTK sans carte graphique repeint en continu, connu depuis l'étape 1) ; ces chiffres Linux ne valent pas pour Windows. Publié avec la Release Diamond 0.5 (`Truck-and-Coach-Hub-Launcher.exe`).

---

# Rapport — Diamond 0.5 (29 novembre 2026, retours de Charles)

- **Carte vide chez Charles (Windows, capture)** : la carte du jeu ne démarrait pas, carte.js passait sur l'ancienne carte, que Diamond 0.3 cachait : écran gris. Corrigé : l'ancienne carte (avec les villes) revient en secours seulement dans ce cas, et la raison de l'échec s'affiche sur la carte. Les erreurs de Node (relais + server.js) remontent maintenant dans ce message. Le workflow installe l'appli en silencieux et lance le serveur de carte avec le Node fourni, comme Diamond (étape « Contrôle de la carte »).
- **Feuille de route → Dépenses vide** : normal, Diamond avait un historique vierge. Au premier lancement, `donnees.json` est maintenant copié depuis la bêta (sinon la version normale), jamais modifié à la source (`telemetrie/src/reprise.rs`, testé).
- **Marketplace** : visible dans la barre de l'accueil et dans le menu principal (sous Entreprise), retirée du burger, avec un bouton Retour (`fonctionnalites/marketplace/ecran/`). `app/` inchangé.
- **Côtes décalées (captures de Charles : Espagne, Baltique, Scandinavie, Royaume-Uni)** : les terres venaient des vraies côtes (Natural Earth) déformées pour passer par les villes du jeu ; entre deux villes, la géographie redessinée par SCS ne suit pas. Corrigé dans `tch-map/outils/extraction/terre.ts` (GPL, recompilé dans `tch-map/extraction/extraire.cjs` avec le même commit de TruckSim Maps) : le trait de côte est la silhouette du contenu du jeu (3,5 km autour des routes, carrefours, zones, villes), passages de moins de ~18 km comblés ; les terres réelles ne servent plus qu'au-delà des frontières du jeu (reliées à des terres loin de tout contenu, donc jamais un liseré côtier) et pour remplir les vides fermés surtout terrestres (les vraies mers et lacs fermés restent de l'eau). Essai sur une géographie volontairement décalée : `captures/etape-5/carte-cotes-avant-apres-essai.png` (à gauche avant, à droite après). FORMAT de la carte 3 → 4 : la carte se reprépare seule chez le joueur. Non vérifié sur les vrais fichiers du jeu (absents ici).
- Captures : `captures/etape-5/`.

---

# Rapport — Diamond 0.4 (29 novembre 2026, demande de Charles)

**Mise à jour automatique, comme la bêta.** Charles ne veut plus télécharger l'exe à la main. Plutôt que `tauri-plugin-updater` (qui exige une clé de signature à créer et à ranger dans les secrets GitHub), Diamond reprend le principe d'electron-updater de la bêta : `fonctionnalites/mises-a-jour` (canal.rs : choix de la Release `-diamond.N` la plus récente et lecture de `diamond-latest.json` ; service.rs : recherche, téléchargement avec progression, vérification taille + SHA-256, installation silencieuse `/S /UPDATE /R` qui relance Diamond). Recherche 10 s après le démarrage puis toutes les 30 min ; actif seulement dans une version installée sous Windows (ailleurs : « mode test »). Le workflow joint la fiche à chaque Release et refuse une étiquette dont le numéro n'est pas celui du programme construit (sinon mise à jour en boucle). Testé contre le vrai GitHub (recherche, fiche absente des anciennes Releases → message clair).

- Protection : identique à la version classique (S7 : HTTPS, dépôt fixe, empreinte). Une signature protégerait aussi contre un compte GitHub piraté : à ajouter quand Charles aura une clé (environ une demi-journée).
- Carte sous Windows : les chemins donnés à Node n'ont plus le préfixe `\\?\` de Tauri (cause possible d'une carte qui ne démarre pas). À confirmer sur le PC de Charles.
- Feuille de route décalée : édition de sauvegarde → Diamond 0.5, essais Windows complets → 0.6.

---

# Rapport — Diamond 0.3 (29 novembre 2026, demande de Charles)

**Une seule carte.** Charles a constaté sur la version classique que l'ancienne carte ne charge plus ses images (reproduit ici avec Electron : `captures/etape-3/classique-ancienne-carte-sans-tuiles.png`). La source SCS_Map_Tiles répond pourtant (vérifié le 29 nov.), mais elle est figée en ETS2 1.49 / ATS 1.48. Cause la plus probable chez Charles : les limites de GitHub pour les téléchargements sans compte (une page de carte demande des dizaines d'images d'un coup) ou un filtrage réseau. Non confirmé faute d'accès à son PC. Décision : Diamond n'affiche plus que la carte tirée des fichiers du jeu (TCH Map), toujours à jour.

- Écran propre à Diamond : `fonctionnalites/carte/ecran/carte-diamond.js`, injecté par la coquille dans la fenêtre principale seulement. **`app/` n'est pas modifié** : l'officielle et la bêta ne changent pas.
- Page Carte : plus de choix « Nouvelle / Ancienne carte », plus de panneau de droite (Affichage, tuiles TsMap : ils ne servaient qu'à l'ancienne carte), carte en grand, encart mission (destination, km, temps), préparation de la carte posée en bas de la carte ; « Fichiers du jeu et DLC » déplacé dans Paramètres → Jeu & plugin. Captures : `captures/etape-3/`.
- Si la carte du jeu ne peut pas démarrer, seul son message d'erreur s'affiche (plus de repli silencieux sur l'ancienne carte).
- La feuille de route est décalée d'un numéro : édition de sauvegarde → **Diamond 0.4**, mise à jour signée et essais Windows → **0.5**, finitions → **0.6**.
- Suite proposée : le même ménage sur l'Accueil (4 pastilles d'état, guide de démarrage) et la Télémétrie, page par page, toujours dans Diamond d'abord.

---

# Rapport — Diamond, étape 2 (Diamond 0.2)

Date : 29 novembre 2026. Branche `diamond` (bêta 6 fusionnée). Rien sur `main` ni `beta`, aucune PR, aucune Release. Inventaire détaillé de chaque fonctionnalité : `INVENTAIRE.md`.

## Toutes les fonctionnalités peuvent-elles passer en Rust / Tauri ?

**Oui, toutes peuvent tourner dans Diamond, mais pas toutes en Rust.** Trois morceaux sous licence GPL restent en Node, dans des programmes séparés que Diamond lance et pilote. Aujourd'hui, **76 des 78 fonctions** de `window.tel` marchent dans Diamond, dont 68 entièrement en Rust (les 8 autres pilotent un programme Node). Les 2 dernières n'ont rien de bloquant, il leur faut seulement du temps.

**Ce qui reste en Node, en programme séparé (sidecar), et pourquoi :**

| Programme | Pourquoi il reste en Node |
|---|---|
| Nouvelle carte TCH Map (`tch-map/server.js` + page MapLibre) | Code GPL-3 (issu de TruckSim Maps) : il ne doit pas entrer dans le cœur. La page est du JS de navigateur de toute façon. Diamond le lance par un petit relais (`gpl/relais.cjs`). |
| Préparation de la carte du jeu (`tch-map/extraction/extraire.cjs`) | GPL-3 et ≈ 50 000 lignes de JS compilé : le réécrire n'apporterait rien, il tourne déjà à part. |
| Analyse des mods (`tch-mods/analyse.js`) | GPL-3, et il réutilise le lecteur d'archives de `tch-map/lecteur`. |

Ces trois programmes utilisent un Node fourni avec Diamond sous Windows (`node.exe`, MIT). Le reste ne demande plus aucun programme externe. Le déchiffrement des sauvegardes (`decrypt_truck.exe`) est maintenant une bibliothèque Rust liée directement.

**Ce qui n'est pas encore porté (Rust, pas bloquant) :**

| Fonctionnalité | Raison |
|---|---|
| `atelier.apply`, l'édition de sauvegarde (22 outils Truck Tools) | Environ 900 lignes à porter avec le plus grand soin, car c'est elle qui réécrit les sauvegardes. Il faut corriger S10 et S17 en même temps. Estimation : 3 jours. |
| Mise à jour automatique (`checkUpdate` / `downloadUpdate` / `installUpdate`) | Le plugin officiel `tauri-plugin-updater` exige une **clé de signature** que Charles doit créer et ranger dans les secrets GitHub. En attendant, Diamond est en « mode test », comme la version classique en développement. |

**Effort restant, en étapes hebdomadaires :**

| Étape | Numéro | Contenu |
|---|---|---|
| 3 | Diamond 0.3 | Édition de sauvegarde (`atelier.apply`, S10, S17, comparaison avec le JS sur de vraies sauvegardes). Réécrire les 6 `onclick="…"` de `app/fonctionnalites/outils/outils.js`, bloqués par la CSP. |
| 4 | Diamond 0.4 | Mise à jour signée et canal `diamond-latest.json` (après création de la clé par Charles). Essais complets sous Windows avec le vrai jeu (plugin, HUD transparent, Steam, Discord, TruckersMP, carte WebGL, préparation réelle de la carte), avec les corrections qui en sortiront. |
| 5 | Diamond 0.5 | Finitions : reprise facultative des données de la version classique (`donnees.json` est déjà au même format), arrêt garanti des programmes Node (« Job Object » Windows), Node téléchargé seulement à la première ouverture de la carte ou des mods (installateur ≈ 3 Mo au lieu de 27 Mo), signature du programme (certificat). |

Soit **2 semaines pour la parité complète** (0.3 et 0.4), plus 1 semaine de finitions.

## ⚠ À discuter avant d'aller plus loin : la mémoire sous Windows

La recommandation de l'étape 1 disait : « si Diamond ne montre pas de gain net sous Windows, il faudra en parler ». **Résultat : pas de gain de mémoire sous Windows.**

Mesures faites par le même workflow (run n° 9), sur la même machine Windows de GitHub, avec des données vierges, 15 s après le lancement, en comptant tous les processus :

| | Electron 45.5 (version classique, bêta 6) | Diamond 0.2 (WebView2) |
|---|---|---|
| Mémoire (working set, tous processus) | **353 Mo** (4 processus) | 367 Mo (7 processus) |
| Taille sur le disque | 378 Mo (dossier installé) | programme **12,8 Mo** · installateur **27,4 Mo** (dont Node ≈ 25 Mo compressé) |

Linux (Xvfb, sans carte graphique, médiane de 3 lancements) : Diamond 0.2 occupe 632 Mo RSS / 462 Mo PSS ; c'était 595 / 432 pour Diamond 0.1 et 705 / 345 pour Electron, mesuré à l'étape 1.

**Lecture honnête.** WebView2, c'est le moteur Chromium d'Edge : à l'écran d'accueil, il consomme autant qu'Electron. Le petit écart vient de la télémétrie, de Discord et des fils d'arrière-plan, qui démarrent tout de suite. Les vrais gains de Diamond sont ailleurs :

- **Taille** : environ 14 fois plus petit avec Node, environ 100 fois sans.
- **Sécurité** : chaque fenêtre n'a que ses commandes, et le HUD n'en a **aucune** (S3). La CSP est stricte. Il n'y a plus de commande Windows (`reg`, `tasklist`), plus de programme de déchiffrement externe, et l'écriture est atomique partout (G5, G12, G18, S9, S11, S17, S20, S22).
- **Vitesse du cœur** : le bilan d'une sauvegarde de 12 Mo prend 0,12 s au lieu de 0,9 à 4 s.
- **Tests** : 210 tests Rust, lancés aussi sous Windows à chaque push.

Si le but premier était de consommer moins de mémoire, Diamond ne l'atteint pas. Charles doit décider si les autres gains justifient de continuer.

## Ce qui a été porté à l'étape 2

| Lot | Contenu | Où |
|---|---|---|
| a | Paramètres complets, jeu actif, accent Windows, liens, plugin du jeu, lancement, inventaire du jeu, journal / Feuille de route | `fonctionnalites/parametres`, `jeu` |
| b | Télémétrie complète (sortie identique au JS au bit près sur 5 003 paquets du simulateur), HUD par-dessus le jeu dans sa propre fenêtre sans aucune commande | `telemetrie`, `hud`, `coquille/src/hud.rs` |
| c | Profils, sauvegardes en lecture (DecryptTruck en bibliothèque), Atelier (10 lectures + 9 opérations), espace Entreprise | `atelier` |
| d | News et profil Steam (clé chiffrée par DPAPI), Discord Rich Presence, TruckersMP, compte / rangs / clés (aperçu local) | `steam`, `discord`, `acces` |
| e | Marketplace (rien à porter, page seule), analyse des mods (Node séparé) | `mods` |
| f | Ancienne carte (protocole `tchmap://`, tuiles téléchargées et gardées), TCH Map et préparation de la carte du jeu (Node séparé) | `carte`, `gpl/relais.cjs` |

Les bibliothèques Rust ne dépendent pas de Tauri. Elles font environ 11 200 lignes, tests compris, et la coquille environ 1 075. Aucun fichier ne dépasse ~320 lignes. **Tests** : 210 réussis sous Linux et sous Windows (le workflow les lance avec `--no-fail-fast`). Le premier passage sous Windows a trouvé 2 vrais défauts, corrigés : l'écriture sur le disque d'une copie de fichier, et des fichiers d'essai convertis en CRLF.

**Essais sous Linux (Xvfb + simulateur)** : accueil, Télémétrie avec mission, Paramètres, HUD par-dessus le jeu, Feuille de route, ancienne carte (tuiles téléchargées puis gardées), serveur TCH Map (lancé, puis arrêté à la fermeture). Captures dans `captures/etape-2/`. La nouvelle carte reste blanche sous Xvfb, faute de WebGL ; le même serveur s'affiche correctement dans Chromium.

**Pas encore essayé faute de jeu, de Windows interactif ou d'Internet ici** : installation du plugin dans le vrai jeu, transparence du HUD sous Windows, Steam, TruckersMP, Discord réel, préparation réelle de la carte, page Atelier sur de vraies sauvegardes Windows (déjà comparée au JS sur 3 vraies sauvegardes sous Linux).

## Où télécharger l'exe

Workflow « Diamond (prototype) », run n° 9 (commit `5544a71`), artefact `truck-coach-hub-diamond-windows` : installateur NSIS de 27,4 Mo, gardé 30 jours. Pas de Release : pour en publier une, il faut lancer « Run workflow » avec « Publier » coché et l'étiquette `v0.2.0-diamond.1`.

---

# Annexe : rapport de l'étape 1 (Diamond 0.1)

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
- [x] Lot e (29 nov.) : Marketplace (rien à porter), analyse des mods par `tch-mods/analyse.js` dans un processus Node séparé (hôte Rust `fonctionnalites/mods`).
- [x] Lot f (29 nov.) : ancienne carte (`tchmap://`, téléchargement + cache vérifiés), TCH Map et préparation de la carte du jeu en programmes Node séparés (relais `gpl/relais.cjs`), lancement automatique 20 s après le démarrage.
- [x] Fin (29 nov.) : Node fourni sous Windows, mesures Electron / Diamond sous Windows dans le workflow, 2 défauts Windows corrigés, inventaire (`INVENTAIRE.md`), Diamond 0.2. **Prochain lot : Diamond 0.3 (édition de sauvegarde).**

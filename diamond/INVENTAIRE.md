# Inventaire complet : version classique → Diamond (étape 2, 29 novembre 2026)

Toutes les fonctionnalités de la version classique (Electron 45, bêta 6 : `main.js`, `preload.js`, `src/`, `app/`, `plugin/`, `tch-map/`, `tch-mods/`, workflows) et leur équivalent dans Diamond (Tauri 2.13 / Rust).

**Verdict** : ✅ portable · 🟡 portable avec effort ou compromis · 🔴 bloquant, à garder en Node ou en programme séparé.
**État dans Diamond** : ✅ fait et testé · 🔶 fait, pas encore essayé sous Windows avec le vrai jeu · ⏳ à faire.

Crates et plugins cités : vérifiés sur crates.io le 29 novembre 2026 (versions dans les `Cargo.toml`). Plugins officiels Tauri : `tauri-plugin-opener` 2.7, `tauri-plugin-dialog` 2.8, `tauri-plugin-single-instance` 2.5 ; `tauri-plugin-updater` 2.x pour la suite (les 3.0 ne sont qu'en alpha).

## 1. Fonctionnalités

| Fonctionnalité | Fichiers classiques | Équivalent Rust / Tauri | Verdict | Raison | État Diamond |
|---|---|---|---|---|---|
| Fenêtre principale, une seule instance, navigation verrouillée | `main.js` (createWindow, lockDown, requestSingleInstanceLock) | `WebviewWindowBuilder` + `on_navigation`, `tauri-plugin-single-instance` | ✅ | API directe de Tauri | ✅ |
| Permissions web refusées (caméra, micro…) | `main.js` (setPermissionRequestHandler) | rien à faire : WebView2 / WebKitGTK sans permission accordée, CSP stricte | ✅ | Tauri n'accorde rien par défaut | ✅ |
| Interface (toutes les pages) | `app/` | chargée telle quelle (`frontendDist`) | ✅ | HTML/JS partagé | ✅ (1 ligne ajoutée dans `carte.js`, voir § 3) |
| Pont `window.tel` | `preload.js` | `coquille/src/pont.js` + commandes Tauri, une capability par fenêtre | ✅ | invoke + événements | ✅ 76 / 78 fonctions |
| **Télémétrie** (UDP du plugin, missions, km, session, totaux) | `src/telemetry.js`, `src/coach.js` | `fonctionnalites/telemetrie` (std `UdpSocket` + `socket2` pour le partage du port) | ✅ | logique pure | ✅ sortie identique au JS au bit près (5 003 paquets du simulateur) |
| Historique `donnees.json` | `src/telemetry.js` | même crate, écriture `.tmp` + renommage | ✅ | | ✅ G5 et G12 corrigés |
| Car / bus (coachVehicles, car_job) | `src/coach.js`, `main.js` | `telemetrie` + `parametres::noter_vehicule_car` | ✅ | | ✅ |
| **HUD dans l'appli** (aperçu) | `app/hud-*.js` | interface inchangée | ✅ | | ✅ |
| **HUD par-dessus le jeu** (fenêtre transparente, traversée par la souris) | `main.js` (syncHud, hudData) | fenêtre Tauri `transparent`, `always_on_top`, `skip_taskbar`, `focusable(false)`, `set_ignore_cursor_events` ; `fonctionnalites/hud` | 🟡 | même limite qu'Electron : jeu en « plein écran fenêtré » | 🔶 marche sous Linux (fond noir sans compositeur) ; à vérifier sous Windows |
| **Paramètres** (lecture, enregistrement, jeu actif, copie entre jeux, migration) | `src/settings.js`, `src/game-settings.js`, `main.js` | `fonctionnalites/parametres` | ✅ | | ✅ S9, G5, G12 |
| Couleur d'accent Windows (+ changement) | `main.js` (systemPreferences) | `winreg` : `HKCU\…\DWM\AccentColor`, vérifié toutes les 5 s | ✅ | | 🔶 |
| Réglages récupérés (avertissement) | `main.js` (dialog.showMessageBox) | `tauri-plugin-dialog` | ✅ | | ✅ |
| **Profils** (liste, supprimés, copies) | `src/atelier.js` | `fonctionnalites/atelier` | ✅ | | ✅ |
| **Sauvegardes : lecture et déchiffrement** | `src/save-editor.js` + programme `decrypt_truck.exe` | bibliothèque Rust `decrypt_truck` (DecryptTruck, MIT) liée directement | ✅ | DecryptTruck est déjà en Rust | ✅ plus de programme externe ni de fichier temporaire ; 7× plus rapide |
| Bilan d'une sauvegarde (argent, XP, flotte, garages…) | `src/save-editor.js`, `src/save-tools.js` | `atelier::summary` | ✅ | | ✅ identique au JS sur 3 vraies sauvegardes |
| Analyse des sauvegardes (corrompues ?) | `src/atelier.js` | `atelier::analyze` | ✅ | | ✅ (une panique de DecryptTruck sur fichier tronqué est rattrapée) |
| Copies, restauration, duplication, suppression de profil | `src/atelier.js` | `atelier` (copies préparées à côté puis renommées) | ✅ | | ✅ G18, G12 |
| Console, convoi, caméras, copie des réglages entre profils | `src/atelier.js` | `atelier::config` | ✅ | | ✅ S11 |
| Jeu ouvert ? (refus des modifications) | `tasklist` | `sysinfo` (feature `system`) | ✅ | plus de commande | ✅ G6 |
| **Édition de sauvegarde** (`atelier.apply`, 22 outils Truck Tools) | `src/save-tools.js`, `src/save-editor.js` | `fonctionnalites/atelier/src/edition.rs` | ✅ | même texte que le JS (15 cas comparés, `tools/edition-reference.cjs`), S10 et S17 corrigés, écriture atomique | ✅ lot 5 de Diamond 1.0 |
| **Espace Entreprise** (Vue d'ensemble, Flotte, Garages, Finances) | `app/fonctionnalites/entreprise/` | lit `atelier.summary` et `journal()` | ✅ | | ✅ |
| **Feuille de route** (Trajets, Calendrier, Rapports, Dépenses) | `app/fonctionnalites/feuille-de-route/` | `journal()` de la télémétrie | ✅ | | ✅ |
| **Plugin du jeu** : trouver ETS2 / ATS, installer la DLL | `src/plugin-installer.js` (`reg query`) | `fonctionnalites/jeu` (`winreg`, libraryfolders.vdf), DLL en ressource | ✅ | | 🔶 à essayer sous Windows avec le jeu |
| Choisir le dossier du jeu | `main.js` (dialog) | `tauri-plugin-dialog` (choix de dossier) | ✅ | | 🔶 |
| Lancer le jeu (`steam://rungameid`) | `main.js` | `tauri-plugin-opener` | ✅ | | 🔶 |
| Inventaire du jeu (DLC, mods, version) | `src/game-content.js` | `jeu::contenu` | ✅ | | ✅ |
| Plugin DLL lui-même (C++ dans le jeu) | `plugin/` | inchangé : la même DLL | ✅ | programme du jeu, pas de l'appli | ✅ |
| **Liens** (TruckersMP, Trucky, TrucksBook, HaulMP, GitHub, dossier des mods) | `main.js` (shell.openExternal) | `tauri-plugin-opener` côté Rust, table fixe | ✅ | | ✅ G16 corrigé |
| **News Steam** | `src/steam-news.js` | `fonctionnalites/steam` (`ureq` 3 + rustls) | ✅ | | 🔶 réseau bloqué ici : à essayer |
| **Profil Steam** + clé Web API chiffrée | `src/steam.js`, `main.js` (safeStorage) | `steam` + DPAPI (`windows-sys`) | 🟡 | la clé enregistrée par Electron n'est pas relisible : à ressaisir une fois | 🔶 S20, S22 corrigés |
| **Discord Rich Presence** | `src/discord-presence.js` | `fonctionnalites/discord` (protocole IPC écrit en Rust, tube nommé) | ✅ | | 🔶 testé avec un faux Discord |
| **TruckersMP** (VTC du joueur) | `src/acces/vtc.js` | `fonctionnalites/acces::vtc` (`ureq`) | ✅ | | 🔶 réseau bloqué ici |
| **Compte, rangs, clés** (aperçu local) | `src/acces/*` | `fonctionnalites/acces` | ✅ | | ✅ (toujours aucune protection réelle : S14) |
| **Marketplace** | `app/fonctionnalites/marketplace/` | rien : page d'interface seule, aucune fonction du noyau | ✅ | | ✅ |
| **Mods : analyse** | `tch-mods/analyse.js` (GPL-3) | 🔴 reste en **Node**, programme séparé ; hôte Rust `fonctionnalites/mods` | 🔴 | code GPL + lecteur d'archives JS : ne doit pas entrer dans le cœur | ✅ via Node fourni (testé avec le vrai `analyse.js`) |
| Mods : ouvrir Workshop / fichier / dossier | `main.js` | `mods::ouvrir_cible` + `tauri-plugin-opener` | ✅ | | ✅ |
| **Ancienne carte** (tuiles TsMap, cache, protocole `tchmap://`) | `src/map.js`, `src/map-tileset.js` | `fonctionnalites/carte::Tuiles` + `register_asynchronous_uri_scheme_protocol` | ✅ | | ✅ (téléchargement + cache vérifiés) |
| **Nouvelle carte TCH Map** (serveur local + page) | `tch-map/server.js`, `tch-map/viewer/` (GPL-3) | 🔴 reste en **Node** (serveur séparé) ; relais `gpl/relais.cjs` ; hôte Rust `carte::ServeurCarte` | 🔴 | code GPL ; MapLibre (WebGL) dans une iframe | 🔶 serveur et iframe OK ; affichage WebGL à vérifier sous Windows |
| **Préparation de la carte du jeu** (lecture des .scs) | `tch-map/extraction/extraire.cjs` (GPL-3, 13 Mo) | 🔴 reste en **Node** ; hôte Rust `carte::CarteJeu` | 🔴 | 50 000 lignes de JS GPL ; réécriture inutile | 🔶 testé avec un faux extracteur ; à essayer sur le vrai jeu |
| Notifications | (page « bientôt » seulement) | — | ✅ | rien à porter | ✅ |
| Raccourcis clavier | `app/` (keydown) | interface inchangée | ✅ | pas de raccourci global dans `main.js` | ✅ |
| **Mises à jour automatiques** | `electron-updater` | `fonctionnalites/mises-a-jour` (`ureq` + `sha2`) : Releases `-diamond.N` + `diamond-latest.json`, empreinte SHA-256, installateur NSIS `/S /UPDATE /R` | ✅ | même principe et même protection que la bêta (S7) ; signature à ajouter plus tard | 🔶 Diamond 0.4, à essayer au passage 0.4 → 0.5 |
| **Installateur** | `electron-builder` NSIS | bundler Tauri NSIS (par utilisateur, à côté de l'officielle et de la bêta) | ✅ | | ✅ construit par `diamond.yml` |
| Signature du programme (certificat) | — | — | 🟡 | certificat payant à acheter | ⏳ |
| Version affichée, canal | `main.js` | `fonctionnalites/mises-a-jour` | ✅ | | ✅ « Diamond 0.5 » (1.0 en préparation) |

## 2. Les 78 fonctions de `window.tel`

| Fonction(s) | Commande(s) Diamond | Verdict | État |
|---|---|---|---|
| `snapshot`, `journal`, `telemetryCapabilities`, `map.history` | `telemetrie_*`, `carte_historique` | ✅ | ✅ |
| `getSettings`, `setSettings`, `setGame`, `setGameKey`, `copyGameSettings`, `onSettingsChanged` | `parametres_*`, événement `settings-changed` | ✅ | ✅ |
| `systemAccent`, `onSystemAccent` | `accent_systeme`, événement `system-accent` | ✅ | 🔶 |
| `testHud`, `onHud` | `hud_test`, événement `hud` (fenêtre HUD seulement) | 🟡 | 🔶 |
| `pluginStatus`, `installPlugin`, `chooseGameFolder`, `launchGame`, `gameContent`, `openLink` | `plugin_*`, `jeu_*`, `lien_ouvrir` | ✅ | 🔶 |
| `steamNews`, `integrationStatus`, `setSteamApiKey`, `clearSteamApiKey`, `steamProfile` | `steam_*`, `integration_etat` | ✅ / 🟡 (clé à ressaisir) | 🔶 |
| `testDiscordPresence` | `discord_tester` | ✅ | 🔶 |
| `acces.info`, `session`, `ranks`, `saveRank`, `deleteRank`, `keys`, `createKeys`, `revokeKey`, `redeem`, `previewAs`, `reset` (11) | `acces_*` | ✅ | ✅ |
| `acces.vtc` | `acces_vtc` | ✅ | 🔶 |
| `atelier.status`, `profiles`, `deletedProfiles`, `editorInfo`, `slots`, `summary`, `analyze`, `consoleState`, `cams`, `convoy` (10) | `atelier_*` | ✅ | ✅ |
| `atelier.backup`, `restore`, `deleteBackup`, `deleteProfile`, `purgeDeleted`, `duplicate`, `setConsole`, `setConvoy`, `copyConfig`, `openBackups` (10) | `atelier_*` | ✅ | ✅ |
| `atelier.apply` | `atelier_modifier` → « Pas encore disponible dans Diamond. » | 🟡 | ⏳ |
| `map.info`, `selectTileset`, `useLegacy`, `cache`, `clearCache` | `carte_*`, protocole `tchmap` | ✅ | ✅ |
| `tchMap.start`, `visible`, `theme`, `jeuStatut`, `preparer`, `annuler`, `onProgression` | `tchmap_*`, événement `tchmap-progression` | 🔴 (Node) | 🔶 |
| `mods.analyser`, `mods.ouvrir`, `mods.onProgression` | `mods_*`, événement `mods-progression` | 🔴 (Node) | ✅ |
| `updateStatus`, `checkUpdate`, `downloadUpdate`, `installUpdate` | `version_etat`, `version_verifier`, `version_telecharger`, `version_installer` | ✅ | 🔶 (Diamond 0.4) |

**Total** : 78 fonctions. **76 branchées** sur du code réel (dont 8 qui pilotent un programme Node pour le code GPL). **2 pas encore** : `atelier.apply` (édition de sauvegarde) et la vraie mise à jour (`checkUpdate` / `downloadUpdate` / `installUpdate` répondent comme en mode test, ce qui compte comme une seule fonctionnalité).

## 3. Changements faits hors de `diamond/`

- `app/fonctionnalites/carte/carte.js` : une ligne. L'adresse des tuiles lit `window.TCH_TUILES` (posé par le pont Diamond : `http://tchmap.localhost/` sous Windows, car WebView2 sert les protocoles de Tauri ainsi). Sans pont Diamond, `tchmap://` comme avant : aucun effet sur la version classique.
- `.github/workflows/diamond.yml` : Node fourni sous Windows, tests sans arrêt au premier échec, mesure de la version Electron.
- Fusion de `claude/beta-6` dans `diamond` (aucun conflit).

# Carte (`tch-carte`)

Partie « hôte » de la carte, en Rust, sans Tauri. Port de `src/map.js`, `src/map-tileset.js` et des objets `tchMap` / `carteJeu` de `main.js`.

**Aucun code GPL ici.** TCH Map (`tch-map/`, GPL-3) reste en Node, dans ses propres processus, lancés avec un `node` fourni à part, et ne reçoit que des messages JSON :

- serveur : `node gpl/relais.cjs tch-map/server.js "<données>/TCH Map"` (le relais traduit lignes JSON ↔ canal de messages de Node) ;
- préparation : `node --max-old-space-size=4096 tch-map/extraction/extraire.cjs <dossier du jeu> <sortie>`.

Aucun shell, aucun `cmd /c`. Les seuls éléments qui viennent de l'interface sont un code de jeu (`'ats'`, sinon `'ets2'`) et un chemin de tuile vérifié. Les autres chemins sont fixes et construits par la coquille.

## Branchement (coquille)

```rust
let tuiles = Tuiles::new(donnees.join("Carte (cache)"));
tuiles.charger(&settings["mapTilesets"]);
let carte_jeu = CarteJeu::new(donnees.join("TCH Map"), res.join("tch-map"), node.clone());
let serveur = Arc::new(ServeurCarte::new(res.join("tch-map"), res.join("gpl/relais.cjs"), node, donnees.join("TCH Map")));
let s = serveur.clone();
carte_jeu.quand_fini(move |game, rev| s.envoyer(&json!({ "type": "donnees", "game": game, "rev": rev })));
// + 5 s plus tard : l'autre jeu, si carteAuto et a_preparer(autre, dossier)
```

| Contrat | Rust | Note |
|---|---|---|
| `map.info()` | `tuiles.info()` | |
| `map.selectTileset(g)` | boîte de dialogue (coquille) → `tuiles.choisir_dossier(g, &dir)` → enregistrer le réglage ; en cas d'échec, remettre l'ancien (`choisir_dossier` ou `oublier`) | renvoie `selected` |
| `map.useLegacy(g)` | `tuiles.oublier(g)` + réglage, puis `tuiles.info()` | |
| protocole `tchmap://` | `tuiles.tuile(hote, chemin)` ou `tuiles.tuile_depuis_adresse(uri)` → `Ok((png, cache_control))` / `Err(statut)` | **bloquant** : `spawn_blocking` (protocole asynchrone de Tauri) |
| `map.cache()` / `map.clearCache()` | `cache_taille()` / `vider_cache()` | |
| `tchMap.start()` | `serveur.demarrer(lire_villes(&app.join("data/villes.js")))` → `{ok, url}` / `{ok: false, error}` | bloquant jusqu'à 15 s |
| `tchMap.visible(on, opts)` | boucle de la coquille : `config` (game, follow), puis toutes les 250 ms `envoyer(&message_etat(&snapshot, &jeu))`, toutes les 5 s `envoyer(&message_trace(&map_history, jeu_en_cours))` | arrêter la boucle quand la page est cachée |
| `tchMap.theme(t)` | `serveur.envoyer(&message_theme(&t))` (`nettoyer_theme` = `pickTheme`) | |
| `tchMap.jeuStatut(g)` | `carte_jeu.statut(g, dossier_jeu)` | dossier trouvé par l'appelant |
| `tchMap.preparer(g)` | `carte_jeu.lancer(g, dossier_jeu, snapshot.connected, false, progression)` | progression → événement `tchmap:progression` |
| `tchMap.annuler()` | `carte_jeu.annuler()` | aussi à la fermeture, avec `serveur.arreter()` |
| lancement automatique (20 s après le démarrage) | `if carteAuto { for g in [actif, autre] { if a_preparer(g, dir) { lancer(g, dir, en_jeu, true, p); break } } }` | |

## Différences avec le JS

- WebView2 (Windows) sert les protocoles de Tauri sous `http://tchmap.localhost/…` : `tuile_depuis_adresse` accepte les deux formes. L'interface devra demander `http://tchmap.localhost/<jeu>/<z>/<x>/<y>.png` sous Windows.
- Plus de `TCH_MAP_SOURCE` : l'adresse des tuiles est fixe.
- Cache écrit dans un `.tmp` puis renommé. Une seule requête par tuile ; un échec est retenu 1 s (le JS gardait aussi la réponse 1 s).
- Messages en français pour `TileMapInfo.json` absent et pour la première tuile absente (le JS donnait l'erreur anglaise de Node).
- Empreinte des `.scs` comparée sans tenir compte de l'ordre des fichiers ; `courant.txt` écrit dans un `.tmp` puis renommé.
- Pas de seconde « vide » entre l'échec et le nouvel essai en mode simple : `statut` reste `en-cours`.
- `lancer` renvoie `{ok: false, error}` (et ne rejette plus) si le dossier de sortie ne peut pas être créé ou si `node` ne démarre pas.
- Sous Windows : aucune fenêtre de console ; la préparation part directement en priorité basse.
- L'arrêt du serveur ferme d'abord l'entrée du relais, qui arrête server.js proprement (2 s, puis arrêt forcé).

## Tests

```
cd diamond && CARGO_TARGET_DIR=/tmp/claude-0/target-carte cargo test -p tch-carte            # 26 tests
cargo test -p tch-carte -- --ignored                                                          # + vrai tch-map/server.js
```

Faux `extraire.cjs` et faux `server.js` écrits dans le dossier temporaire ; `relais.cjs` testé seul ; faux serveur HTTP local pour les tuiles. Node : variable `TCH_NODE`, sinon `/opt/node22/bin/node`, sinon `node` du PATH.

## Reste à faire

- Branchement dans la coquille (commandes, protocole `tchmap`, boucle d'envoi, lancement automatique, événement de progression) : environ 1 jour.
- Fournir `node` (programme annexe Tauri) et copier `tch-map/` + `gpl/relais.cjs` dans les ressources : environ 0,5 jour.
- Test réel de la préparation sur un vrai jeu (Windows) : environ 0,5 jour.
- Si le relais est arrêté de force (gestionnaire des tâches), server.js reste ouvert : un « Job Object » Windows réglerait ça : environ 0,5 jour.

# Mods (`tch-mods`)

Partie « hôte » de l'analyse des mods, en Rust, sans Tauri. Port de `modsAnalyse` et de `mods:ouvrir` (`main.js`).

**Aucun code GPL ici.** L'analyse est le programme séparé `tch-mods/analyse.js` (GPL-3), lancé avec un `node` fourni à part : `node tch-mods/analyse.js <tmp>/demande.json`. Il lit aussi `tch-map/lecteur/` : les deux dossiers doivent rester côte à côte. Lecture seule.

## Branchement (coquille)

| Contrat | Rust |
|---|---|
| `mods.analyser(g)` | `tch_mods::analyser(g, &atelier, &documents, dossier_jeu, &res.join("tch-mods"), &node, &\|m\| émettre("mods:progression", m))` → `{ok, data}` ; **bloquant** : `spawn_blocking` |
| `mods.ouvrir(q)` | `match ouvrir_cible(&q, &documents) { Cible::Url(u) => ouvrir dans le navigateur, Cible::Montrer(f) => montrer dans l'Explorateur, Cible::Dossier(d) => ouvrir le dossier }` |

`documents` = le dossier Documents de l'utilisateur (le même que pour `Atelier::new`) ; `dossier_jeu` = dossier d'installation trouvé par l'appelant (`None` si absent).

Déroulé de `analyser` : une seule analyse à la fois (« Une analyse est déjà en cours. ») ; dossier temporaire `tch-mods-…` effacé à la fin, même en cas d'erreur ; mods actifs lus dans chaque `profile.sii` déchiffré (`Atelier::texte_profil`) ; sauvegarde la plus récente des 3 profils les plus récents déchiffrée (`slots` + `Atelier::texte_sauvegarde`) ; lignes `@TCH` lues sur la sortie du programme.

## Différences avec le JS

- Déchiffrement intégré (tch-atelier, DecryptTruck) : plus de programme externe.
- `workshop` calculé avec le dossier parent du dossier parent (même résultat que `path.join(dir, '..', '..')` pour un chemin normal).
- `node` introuvable → « Impossible de lancer l’analyse. ».
- `ouvrir_cible` : nom de fichier réduit à son nom simple, `/` comme `\` ; `.` et `..` refusés. `workshopId` accepté en texte ou en nombre.

## Tests

```
cd diamond && CARGO_TARGET_DIR=/tmp/claude-0/target-carte cargo test -p tch-mods   # 6 tests
cargo test -p tch-mods -- --ignored                                                 # + vrai tch-mods/analyse.js
```

Faux `analyse.js` et faux profils dans le dossier temporaire.

## Reste à faire

Branchement dans la coquille (2 commandes + événement) : environ 0,5 jour. Pas d'annulation de l'analyse (le JS n'en a pas non plus).

# Atelier (`tch-atelier`)

Profils et sauvegardes ETS2 / ATS : liste des profils, copies de secours, analyse des sauvegardes abîmées, bilan d'une sauvegarde (lu aussi par l'espace Entreprise), console de développement, convoi, positions de caméra, copie des réglages.

Port en Rust de `src/atelier.js` et des parties **lecture** de `src/save-editor.js` et `src/save-tools.js` (version classique). Bibliothèque **sans Tauri**.

## Utilisation

```rust
let atelier = tch_atelier::Atelier::new(dossier_documents, donnees.join("Sauvegardes de profils"));
let data = atelier.summary("ets2/profiles/4A65616E", "autosave")?; // Ok(data) ou Err("message en français")
```

La coquille enveloppe la réponse en `{ok: true, data}` ou `{ok: false, error}` (voir `CONTRAT-NOYAU.md`, section Atelier). Les fonctions lisent des fichiers parfois gros (un `game.sii` déchiffré fait 10 Mo et plus) : **les appeler hors du fil principal** (`tauri::async_runtime::spawn_blocking`).

L'interface ne donne jamais de chemin : seulement un id de profil `'<jeu>/<profiles|steam_profiles>/<hex>'` (tout autre format → « Profil inconnu. »), un nom de sauvegarde (lettres, chiffres, `_`, `-`) ou un nom de copie (chiffres, `_`, `-`), 64 caractères au plus.

## Fonctions

| Contrat | Rust | État |
|---|---|---|
| `status()` | `status()` | fait |
| `profiles()` | `profiles()` | fait |
| `deletedProfiles()` | `deleted_profiles()` | fait |
| `editorInfo()` | `editor_info()` | fait (`available` toujours vrai) |
| `slots(id)` | `slots(id)` | fait |
| `summary(id, slot)` | `summary(id, slot)` | fait |
| `analyze(id)` | `analyze(id)` | fait |
| `consoleState(game)` / `setConsole(game, on)` | `console_state` / `set_console` | fait |
| `cams(game)` | `cams(game)` | fait |
| `convoy(game)` / `setConvoy(game, big)` | `convoy` / `set_convoy` | fait |
| `backup(id)` / `restore(id, name)` / `deleteBackup(id, name)` | `backup` / `restore` / `delete_backup` | fait |
| `deleteProfile(id)` / `purgeDeleted(id)` | `delete_profile` / `purge_deleted` | fait |
| `duplicate(id, name)` | `duplicate(id, name)` | fait |
| `copyConfig(from, to, files)` | `copy_config(from, to, &files)` (liste vide = tous) | fait |
| `openBackups()` | `dossier_copies()` crée le dossier et le renvoie ; la coquille l'ouvre | fait (partie bibliothèque) |
| (pour `tch-mods`) | `texte_profil(id)` / `texte_sauvegarde(id, slot)` : texte clair déchiffré de `profile.sii` / `game.sii` | fait |
| `apply(id, slot, edits)` | `apply(...)` répond « Pas encore disponible dans Diamond. » | **à faire** (environ 3 jours) |

## Ce qui change par rapport à la version classique

- **Déchiffrement intégré** : la bibliothèque DecryptTruck est appelée directement (licence MIT, © 2024 Fernando Garrido, <https://github.com/CoffeSiberian/DecryptTruck>, même commit que la CI classique). Plus de programme `decrypt_truck.exe`, plus de fichier temporaire.
- **Jeu ouvert** : liste des programmes par la bibliothèque `sysinfo` (aucune commande lancée), une seule fois pour les deux jeux.
- **Plus rapide** : un index des blocs est fait une fois par fichier. Bilan d'un `game.sii` de 12 Mo : environ 0,12 s (le JS : 0,9 à 4 s).
- **Défauts corrigés** : G18 (deux copies dans la même seconde : `_02`, `_03`…), S11 (jeu inconnu → « Jeu inconnu. »), G12 (`config.cfg`, `profile.sii` de la copie, `.etiquette` et fichiers de réglages écrits dans un `.tmp` puis renommés ; une restauration est préparée à côté puis mise en place d'un coup ; une copie de profil aussi), S17 (un `$` dans le nom d'une copie de profil reste un `$`), G6 (aucune commande externe).
- `config.cfg` est lu et écrit en octets : un caractère non UTF-8 n'est plus abîmé.
- Le nom d'une sauvegarde (`slots`) est décodé (`Caf\xc3\xa9` → `Café`).
- `modified` est un nombre entier de millisecondes (le JS donnait parfois des décimales).
- Messages français à la place des messages techniques anglais (fichier absent, bloc `economy` absent…).

## Point d'attention

L'espace de travail compile en `panic = "abort"`. DecryptTruck peut paniquer sur un fichier **binaire tronqué** (cas réel des sauvegardes abîmées que l'analyse doit justement signaler) : la panique est rattrapée dans les tests, mais en version finale elle fermerait l'appli. À décider pour la coquille : passer en `panic = "unwind"`, ou faire l'analyse dans un processus séparé.

## Tests

```
cd diamond && CARGO_TARGET_DIR=/tmp/target-atelier cargo test -p tch-atelier
```

Dossiers de profils factices dans le dossier temporaire du système ; la fausse sauvegarde de `tests/save-tools.test.js` est dans `essais/sauvegarde.sii`. Le test `vraie_sauvegarde_chiffree` utilise les fichiers de test de DecryptTruck s'ils sont présents (variable `TCH_DECRYPT_TEST_DATA` = dossier `tests/test_data` de leur dépôt), sinon il est sauté.

## Reste à faire : `apply` (environ 3 jours)

Réécriture de `game.sii`, `info.sii` et `profile.sii` (argent, XP, compétences, villes, réparations, carburant, plaques, camion, remorque, garages, concessionnaires, téléportation, moteur, badge…). À faire en une fois, avec : chaque nombre vérifié (S10), remplacement littéral (S17), copie « Avant modification », écriture atomique des trois fichiers, et le portage des 17 tests de `tests/save-tools.test.js` + comparaison avec le JS sur de vraies sauvegardes.

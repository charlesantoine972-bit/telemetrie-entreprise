# Paramètres

Les réglages du joueur (`reglages.json`, dans le dossier de données de Diamond, donné par la coquille).
Même forme et mêmes règles que la version classique (`src/settings.js`, `src/game-settings.js`, `main.js`).

## Fichiers

- `src/lib.rs` : valeurs par défaut (`defauts`), fusion avec les réglages lus (`fusionner`), lecture (`lire`).
- `src/stockage.rs` : lecture sûre et écriture atomique du fichier (G5, G12).
- `src/migration.rs` : anciens réglages repris (ancien `theme`, anciennes clés du HUD à plat), `mapTilesets` filtré.
- `src/jeux.rs` : réglages par jeu (ETS2 / ATS) : changer de jeu, copier, réglage d'un seul jeu.
- `src/verification.rs` : vérification de chaque réglage envoyé par l'interface (S9), apparence nettoyée.
- `src/reglages.rs` : `Reglages`, les réglages en mémoire et toutes leurs modifications.
- `src/js.rs` : petites règles de JavaScript à reproduire (valeur « vraie », longueur d'un texte…).

## Ce qu'il faut savoir

- **Fichier abîmé** : il n'est jamais écrasé. Il est renommé `reglages.corrompu-<date>.json`, puis on reprend la
  copie de secours `reglages.bak.json` (refaite au plus une fois par jour). L'état de lecture (`Lecture`) dit s'il
  faut prévenir le joueur : `ok`, `absent`, `restaure`, `defaut` (+ nom du fichier abîmé), ou `erreur`.
- **Fichier impossible à ouvrir** (droits, disque) : réglages par défaut en mémoire et **aucune écriture** tant que
  l'appli tourne (on n'écrase pas un fichier qu'on n'a pas pu lire). La version classique plantait au démarrage.
- **Écriture** : toujours `.tmp` puis renommage. Si elle échoue, l'erreur est renvoyée et les réglages en mémoire
  ne changent pas (sauf jeu détecté en partie et cars reconnus, qui doivent suivre le jeu même sans disque, comme avant).
- **Retour des modifications** (`Effet`) : les réglages complets, `change`, et s'il faut resynchroniser le HUD
  (`hud`) ou Discord (`discord`, avec `reglages.discordClientId`).

## Contrat

`getSettings` ✅, `setSettings` ✅, `setGame` ✅, `setGameKey` ✅, `copyGameSettings` ✅,
`onSettingsChanged` ✅ (côté logique : `changer_jeu_detecte` dit quand l'envoyer ; l'envoi est fait par la coquille).

## Tests

`cargo test -p tch-parametres` (tests de la version classique repris + G5 / G12 + écriture ratée).

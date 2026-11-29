# Jeu et plugin

Trouver Euro Truck Simulator 2 et American Truck Simulator, y installer le plugin de télémétrie, faire
l'inventaire de ce qui est installé, lancer le jeu par Steam. Port de `src/plugin-installer.js`,
`src/game-content.js` et des handlers `game:launch` / `link:open` de la version classique.

## Fichiers

- `src/lib.rs` : liste des jeux, liens connus (`lien`), adresse de lancement Steam, dossier des mods.
- `src/steam.rs` : où est Steam (registre Windows lu directement, jamais la commande `reg`) et ses bibliothèques
  (`libraryfolders.vdf`).
- `src/detection.rs` : jeux trouvés (Steam + dossiers ajoutés à la main), vérification d'un dossier de jeu.
- `src/installation.rs` : copie de la DLL dans `bin\win_x64\plugins` si elle est absente ou différente
  (`.tmp` puis renommage ; une DLL identique n'est pas recopiée).
- `src/contenu.rs` : inventaire `.scs` (DLC), mods, version lue dans `game.log.txt`, empreinte.
- `src/outils.rs` : empreinte SHA-256, dates, codes d'erreur, chemins.

## Ce qu'il faut savoir

- L'installation ne fait rien hors Windows (liste vide), comme la version classique.
- Les dossiers ajoutés à la main sont gardés par les Paramètres (`customGamePaths`) : la coquille vérifie le
  dossier avec `dossier_de_jeu_valide`, l'ajoute avec `tch_parametres::Reglages::ajouter_dossier_jeu`, puis installe.
- `lien(cle)` ne connaît que 5 adresses ; l'interface ne peut jamais donner une adresse libre.
- `dossier_mods(documents, jeu)` prend le jeu actif (G16 corrigé : avant, toujours ETS2).
- `contenu` lit seulement ; un seul inventaire à la fois est à garantir par la coquille.

## Contrat

`pluginStatus` / `installPlugin` ✅ (`installer`), `chooseGameFolder` ✅ côté logique (la fenêtre de choix reste
dans la coquille), `gameContent` ✅ (`contenu`), `launchGame` ✅ côté logique (`adresse_lancement`),
`openLink` ✅ côté logique (`lien`, `dossier_mods`).

## Tests

`cargo test -p tch-jeu` (faux dossiers de jeu dans le dossier temporaire).

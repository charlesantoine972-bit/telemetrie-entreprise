# HUD

- **Logique** : `src/lib.rs` : données du bandeau (profil camion / car, unités, quand l'afficher).
- **Écran** : `app/hud.html` et `app/fonctionnalites/hud/`. L'aperçu du HUD dans l'appli marche déjà grâce à la télémétrie.
- **Tests** : `cargo test -p tch-hud`.
- **Contrat** : à venir : la fenêtre transparente par-dessus le jeu (`onHud`, `testHud`), avec **sa propre permission** limitée à `onHud` (corrige l'équivalent de S3).

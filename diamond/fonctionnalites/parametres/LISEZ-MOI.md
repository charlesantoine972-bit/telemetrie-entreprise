# Paramètres

- **Logique** : `src/lib.rs` : lit `reglages.json` dans le dossier de Diamond, complète avec les valeurs par défaut, réglages par jeu (ETS2 / ATS). Lecture seule ; un fichier abîmé n'est jamais écrasé.
- **Écran** : pour l'instant `app/fonctionnalites/parametres/`.
- **Tests** : `cargo test -p tch-parametres`.
- **Contrat** : `getSettings()` ✅. À venir : `setSettings` (avec les vérifications S9 et l'écriture atomique G12), `setGame`, `setGameKey`, `copyGameSettings`, `onSettingsChanged`.

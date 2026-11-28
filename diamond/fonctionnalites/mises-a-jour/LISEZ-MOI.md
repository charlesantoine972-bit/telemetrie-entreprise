# Mises à jour

- **Logique** : `src/lib.rs` : numéro de version de Diamond (« Diamond 0.1 »).
- **Écran** : pour l'instant `app/fonctionnalites/mises-a-jour/`.
- **Tests** : `cargo test -p tch-mises-a-jour`.
- **Contrat** : `updateStatus()` ✅ (toujours « dev » : pas encore de canal). À venir : canal Diamond séparé, mises à jour **signées** (`checkUpdate`, `downloadUpdate`, `installUpdate`).

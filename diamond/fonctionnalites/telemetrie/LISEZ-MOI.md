# Télémétrie

- **Logique** : `src/lib.rs` : écoute le plugin du jeu (UDP local 127.0.0.1:47311, messages JSON) et fabrique `snapshot()`.
- **Écran** : pour l'instant `app/fonctionnalites/telemetrie/` (interface classique, chargée telle quelle).
- **Tests** : `cargo test -p tch-telemetrie` (dont une vraie réception UDP).
- **Contrat** : `snapshot()` ✅ (état en direct). À venir : comptage des km, missions suivies, historique, `journal()`, `telemetryCapabilities()`.

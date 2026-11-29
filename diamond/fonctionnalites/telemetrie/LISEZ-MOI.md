# Télémétrie

Reçoit les messages du plugin du jeu (UDP local `127.0.0.1:47311`, JSON) et compte les kilomètres.
C'est le portage en Rust de `src/telemetry.js` et `src/coach.js` de la version classique, **avec le même comportement** :
mêmes missions suivies, mêmes km chargé / à vide, même historique, mêmes réponses pour l'interface.

## Ce que la coquille appelle

| Fonction | Rôle (contrat `window.tel`) |
|---|---|
| `Telemetrie::demarrer_avec(dossier)` | Écoute le plugin ; l'historique est lu et écrit dans `dossier/donnees.json`. |
| `Telemetrie::demarrer()` / `demarrer_sur(port)` | Écoute sans historique sur disque (comme avant). |
| `snapshot(&reglages)` | `snapshot()` : état en direct, mission, compteurs, 50 dernières missions. |
| `journal()` | `journal()` : jours et 300 dernières missions, sans tracé GPS. |
| `map_history()` | `map.history()` : tracé de la session et des 40 dernières missions. |
| `capacites(&reglages)` | `telemetryCapabilities()` : ce que le plugin envoie vraiment (diagnostic). |
| `prendre_evenements()` | Évènements depuis le dernier appel : `coachVehicle` / `notCoachVehicle` (à reporter dans `settings.coachVehicles`), `event`, `job`, `history`. |
| `definir_reglages(&reglages)` | Réglages utilisés entre deux appels (à appeler quand ils changent). |
| `historique()` | Résultat de la lecture de `donnees.json` (voir plus bas). |
| `frais()`, `connecte()`, `dernier_paquet()` | Données de moins de 700 ms (HUD), de moins de 3 s, âge du dernier message. |
| `arreter()` | À appeler en quittant : mission en cours notée « interrompue », sauvegarde finale. |

Les réglages ont la forme de `getSettings()` ; la crate ne lit pas `reglages.json`.

## Fichier `donnees.json`

- Même forme que la version classique : on pourra reprendre ses données telles quelles.
- Sauvegarde toutes les 10 s (si quelque chose a changé) et à chaque fin de mission.
- **Écriture sûre (G12)** : fichier `.tmp` complet, puis renommage.
- **Jamais écrasé s'il est abîmé (G5)** : il est renommé `donnees.corrompu-<date>.json`, puis on repart de la copie
  de secours `donnees.bak.json` (refaite au plus une fois par jour). `historique()` et l'évènement `history` le signalent
  (`etat` : `ok`, `absent`, `restaure`, `defaut`, ou `bloque` si le fichier n'a pas pu être lu ni mis de côté : rien n'est alors écrit).

## Organisation

`lib.rs` (fil UDP, API) · `etat.rs` (messages reçus, missions, km) · `suivi.rs` (évènements du jeu, dépenses, fin de mission,
force G, carburant, tracé) · `vues.rs` (réponses pour l'interface) · `mission.rs` · `coach.rs` + `motifs.rs` (car, sans
expressions régulières) · `historique.rs` (fichier) · `js.rs` (règles de JavaScript reproduites : vrai / faux, nombres, arrondis…).

## Tests

`cargo test -p tch-telemetrie` : les cas de `tests/telemetry.test.js` portés tels quels, plus G5 / G12, une vraie réception
UDP et deux écoutes en même temps sur le même port.

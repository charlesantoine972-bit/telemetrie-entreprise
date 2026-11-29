# Accès (compte, rangs, clés, VTC)

- **Logique** : `src/` (bibliothèque `tch-acces`, sans Tauri ; le dossier de données est donné par l'appelant).
  - `rangs.rs` : rangs et permissions (règles de niveau, Fondateur fixe).
  - `cles.rs` : clés `TCH-XXXX-XXXX-XXXX-C` (caractère de contrôle, fautes de frappe tolérées).
  - `fournisseur.rs` : l'aperçu local, rangé dans `acces-apercu.json` (écriture `.tmp` puis renommage).
  - `vtc.rs` : la VTC du joueur sur l'API publique TruckersMP (HTTPS, 10 s maximum).
- **Tests** : `cargo test -p tch-acces` (sans Internet ; le test réseau est `#[ignore]`).
- **Contrat** : `acces.info`, `session`, `ranks`, `saveRank`, `deleteRank`, `keys`, `createKeys`, `revokeKey`,
  `redeem`, `previewAs`, `reset`, `vtc` ✅ (la coquille enveloppe en `{ok, value}` ; `info` sans enveloppe).

## Attention : aperçu local, AUCUNE protection réelle (S14)

Tout est dans un fichier du PC que n'importe qui peut modifier, et « Aperçu en tant que » donne le rang Fondateur
à qui le veut. Ça sert seulement à préparer l'interface. Le futur serveur devra refaire toutes les vérifications.

## Différences avec la version classique

- Si l'écriture du fichier échoue, rien ne change en mémoire (avant : la mémoire était modifiée quand même).
- Un rang ou une clé mal formé dans le fichier est ignoré au lieu de bloquer toute la page.
- Le SteamID (pour `session`, `previewAs`, `vtc`) est passé par la coquille, qui le lit dans les réglages.

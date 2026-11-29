# Steam

- **Logique** : `src/` (bibliothèque `tch-steam`, sans Tauri ; le dossier de données est donné par l'appelant).
  - `actus.rs` : actualités officielles Steam d'ETS2 / ATS, texte nettoyé, liens `https://` seulement, gardées 30 min.
  - `profil.rs` : profil Steam public (pseudo, avatar, heures de jeu), vérification de la clé et du SteamID64.
  - `cle.rs` : clé Steam Web API dans `integrations.json`, toujours chiffrée.
  - `chiffrement.rs` : chiffrement Windows (DPAPI, réservé à l'utilisateur Windows actuel).
  - `http.rs` : HTTPS seulement, 10 s maximum, 1 Mo maximum ; l'adresse (qui contient la clé) n'apparaît jamais dans un message d'erreur.
- **Tests** : `cargo test -p tch-steam` (sans Internet ; le test réseau est `#[ignore]`).
- **Contrat** : `steamNews` ✅, `integrationStatus` ✅, `setSteamApiKey` ✅, `clearSteamApiKey` ✅, `steamProfile` ✅.

## Bon à savoir

- **La clé enregistrée par la version classique n'est pas relue.** Electron la chiffre dans son propre format ;
  Diamond a son propre dossier et son propre `integrations.json`. Il faut ressaisir la clé une fois dans Diamond. C'est voulu.
- **Hors Windows**, le chiffrement est indisponible : l'enregistrement répond « Le stockage chiffré du système est indisponible. »
  La clé n'est jamais écrite en clair.
- **Corrigé par rapport à la version classique** :
  - S20 : un `integrations.json` abîmé compte comme « pas de clé ». On peut ressaisir la clé ou l'effacer (le fichier abîmé est supprimé).
  - S22 : écriture `.tmp` puis renommage ; lire la clé ne réécrit jamais le fichier, donc une clé effacée ne peut pas « revenir ».

# Discord

- **Logique** : `src/` (bibliothèque `tch-discord`, sans Tauri).
  - `lib.rs` : `DiscordPresence` affiche « Euro Truck Simulator 2 · En mission / En conduite » dans le profil Discord du joueur.
  - `ipc.rs` : la petite langue que parle l'application Discord sur le PC (tube nommé `\\.\pipe\discord-ipc-N`
    sous Windows, socket Unix ailleurs). Rien ne passe par Internet.
- **Tests** : `cargo test -p tch-discord` (un faux Discord, `faux.rs`, remplace le vrai).
- **Contrat** : `testDiscordPresence(clientId)` ✅.

## Bon à savoir

- Aucune bibliothèque Discord externe : le protocole est court (poignée de main + `SET_ACTIVITY`). L'écrire ici
  permet de mettre une limite de temps à chaque échange : on n'attend jamais Discord plus de 3 secondes.
- Discord fermé : on réessaie au plus toutes les 15 secondes, comme la version classique.
- Différence : la présence n'est renvoyée que si elle a changé (la version classique la renvoyait toutes les 10 s).
- La coquille appelle `update(snapshot)` toutes les 10 s, `set_client_id` quand les réglages changent et `disconnect` en quittant.

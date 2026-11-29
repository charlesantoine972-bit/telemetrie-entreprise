# Notes de version — Truck & Coach Hub Diamond

Diamond est une appli séparée, en préparation. Ses notes sont ici, jamais dans celles de la version classique. Rubriques, dans cet ordre : Nouveautés, Améliorations, Changements, Corrections.

## Diamond 1.0 — en préparation

La première vraie version de Diamond. Elle regroupera les corrections des audits du 29 novembre, l'accessibilité, des Paramètres simplifiés, la modification des sauvegardes, le panneau « Modes de jeu » avec le Mode réaliste (chronotachygraphe, usure de la batterie), les Dépenses « rentabilité » et le débrief de fin de mission. Suivi détaillé : `TABLEAU-DE-BORD.md`.

## Diamond 0.1 à 0.5 — 28 et 29 novembre 2026 · Préversions

Cinq préversions de test, publiées en deux jours, qui forment ensemble la base de Diamond. Elles s'installent à côté de la version normale et de la bêta, avec leurs propres données.

**Nouveautés**

- Une appli à part, en Rust (Tauri) : l'écran d'accueil habituel, avec le choix entre ETS2 et ATS.
- Télémétrie complète : mission en cours, kilomètres chargés et à vide, historique des trajets, Feuille de route avec calendrier, rapports et dépenses.
- HUD par-dessus le jeu, comme dans la version normale.
- Réglages enregistrés, séparés pour ETS2 et ATS.
- Truck & Coach Tools : liste des profils, bilan et vérification des sauvegardes, copies de secours, restauration, duplication, console, convoi, caméras.
- Espace Entreprise lu depuis ta sauvegarde : Vue d'ensemble, Flotte, Garages, Finances.
- Plugin du jeu installé tout seul, bouton « Lancer » par Steam.
- News Steam, profil Steam, Discord, TruckersMP et compte (aperçu).
- Carte tirée des fichiers de ton jeu, avec ses DLC ; l'ancienne carte revient en secours si elle ne peut pas démarrer, avec la raison affichée.
- Analyse des mods.
- Mise à jour automatique depuis GitHub, comme la bêta : Diamond ne prend jamais une version officielle ou bêta, et l'inverse non plus.
- Marketplace dans la barre de l'accueil et dans le menu principal.
- Au premier lancement, l'historique de tes trajets est repris de la bêta (sinon de la version normale), sans toucher au fichier d'origine.
- Launcher à part (`Truck-and-Coach-Hub-Launcher.exe`) : les trois versions installées et leur benchmark.

**Améliorations**

- Bilan d'une sauvegarde environ 7 fois plus rapide, sans programme extérieur.
- Fichiers (réglages, historique, clé Steam) protégés contre les coupures de courant.
- Sur le PC de Charles (benchmark, 3 essais) : fenêtre prête en 0,19 s au lieu de 0,65 s, 364 Mo de mémoire au lieu de 419 Mo, 113 Mo sur le disque au lieu de 272 Mo.

**Changements**

- La clé Steam Web API est à ressaisir une fois dans Diamond.
- L'installateur fait environ 27 Mo : il contient Node, qui fait tourner la carte et l'analyse des mods.

**Corrections**

- Côtes de la carte tracées à partir du jeu lui-même : plus de route dans la mer ni de terre qui dépasse.

**Ce qui manque encore**

- La modification d'une sauvegarde (argent, XP, outils du camion…).
- Plusieurs défauts relevés par les audits du 29 novembre : voir `TABLEAU-DE-BORD.md`.

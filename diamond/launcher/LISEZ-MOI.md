# Truck & Coach Hub Launcher

Petit programme à part (un seul `.exe`, sans installation) pour Charles :

- **Versions installées** : trouve l'officielle, la bêta (Electron) et Diamond (Tauri / Rust) dans les programmes installés de Windows (registre « Uninstall »), sinon dans leurs dossiers habituels ; un programme peut aussi être choisi à la main. Bouton « Ouvrir » pour chacune.
- **Benchmark** : en mode « invisible » (par défaut, Windows), chaque version démarre **réduite dans la barre des tâches, sans prendre le focus** : elle tourne normalement (fenêtre, page, processus) mais rien ne s'ouvre devant le joueur ; si elle s'affiche quand même, le launcher la réduit aussitôt. (Un bureau Windows caché a été essayé : le moteur web s'y ferme aussitôt.) Résultat façon logiciel de benchmark : un **score** par version (1000 = la meilleure partout ; moyenne géométrique de « meilleure valeur / sa valeur » sur chaque mesure) et une barre par mesure. Mode visible possible (case à décocher).
- **Déroulé** : lance chaque version à son tour (ordre alterné d'un essai à l'autre), puis la ferme. Mesures :
  - **démarrage** : temps jusqu'à l'apparition de la fenêtre principale (Windows) ;
  - **mémoire** : tous les processus de la version, 15 s après le lancement ;
  - **processeur au repos** : entre 5 s et 15 s (avant que la préparation automatique de la carte ne démarre, à 20 s) ;
  - **taille sur le disque** : dossier d'installation.
  Médiane des essais, meilleure valeur en vert, écart de Diamond par rapport à l'officielle (sinon la bêta). Les 20 derniers tests sont gardés.

Logique : `../fonctionnalites/banc` (sans Tauri, testée). Ici : la fenêtre (`ecran/`, aucun script en ligne) et 6 commandes.

Construction : `cd launcher && npx tauri build --no-bundle` → `target/release/truck-coach-hub-launcher.exe` (fait par le workflow, publié avec les Releases Diamond sous le nom `Truck-and-Coach-Hub-Launcher.exe`).

Limites : sous Linux, le démarrage n'est pas mesuré (détection de fenêtre propre à Windows). La mesure dépend du PC (antivirus, disque, autres programmes ouverts) : faire au moins 3 essais, PC au repos.

Vérification : `truck-coach-hub-launcher.exe --mesurer <exe> <sortie.json> [--visible]` mesure une version sans fenêtre de launcher (utilisé par le workflow sur l'appli installée).

# gpl/ : code sous licence GPL-3, tenu à l'écart

Emplacement réservé aux deux programmes sous GPL-3 :

- **carte** : aujourd'hui `tch-map/` (issu de TruckSim Maps) ;
- **analyse des mods** : aujourd'hui `tch-mods/`.

Règles :

- Ce sont des **programmes séparés**. Ils ne sont jamais compilés ni liés dans la coquille ou dans `fonctionnalites/`.
- Ils parlent à l'appli uniquement par **messages** (JSON sur l'entrée/sortie standard ou serveur local `127.0.0.1` protégé par un jeton, comme `tch-map/PROTOCOLE.md`).
- Chacun garde son `LICENSE` et sa mention dans `THIRD_PARTY_NOTICES.txt`.
- Dans Diamond, ils seront lancés comme **programmes annexes** (« sidecar » Tauri). Au début : les programmes Node actuels, avec un Node fourni à part ; plus tard, éventuellement réécrits.

Rien n'est encore copié ici à l'étape 1 : la carte et les mods arrivent en dernier (voir `../RAPPORT.md`).

## `relais.cjs` (à nous, pas sous GPL)

Petit programme Node qui ne sert que de relais : `node relais.cjs <programme.js> [arguments…]` lance le programme avec le canal de messages de Node, transmet chaque ligne JSON de son entrée standard (`child.send`) et écrit chaque message reçu en ligne `@TCH <json>` sur sa sortie. Il s'arrête avec le programme (même code) et arrête le programme quand son entrée se ferme. Utilisé par `fonctionnalites/carte` pour `tch-map/server.js`, qui attend `process.on('message')` (canal que Rust ne sait pas ouvrir simplement sous Windows).

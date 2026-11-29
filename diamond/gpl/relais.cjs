// Relais de messages entre Truck & Coach Hub Diamond (Rust) et un programme Node séparé (ex. tch-map/server.js).
// Ce petit programme ne sert QUE de relais : il ne contient aucun code de la carte ni des mods.
// Raison : server.js attend le canal de messages de Node (process.on('message')), que Rust ne sait pas
// ouvrir simplement sous Windows. Diamond parle donc au relais par l'entrée / la sortie standard :
//   - chaque ligne JSON reçue sur l'entrée standard est transmise au programme (child.send) ;
//   - chaque message du programme est écrit sur la sortie standard : une ligne « @TCH <json> » ;
//   - le programme s'arrête → le relais s'arrête avec le même code ;
//   - l'entrée standard se ferme (Diamond arrêté ou fermé) → le relais arrête le programme.
// Usage : node relais.cjs <programme.js> [arguments…]
'use strict';
const { fork } = require('node:child_process');
const readline = require('node:readline');

const [script, ...args] = process.argv.slice(2);
if (!script) { process.stderr.write('Usage : node relais.cjs <programme.js> [arguments…]\n'); process.exit(2); }
const child = fork(script, args, { stdio: ['ignore', 'ignore', 'inherit', 'ipc'], windowsHide: true });
const arreter = () => { try { child.kill(); } catch {} };

child.on('message', (m) => { try { process.stdout.write('@TCH ' + JSON.stringify(m) + '\n'); } catch {} });
child.on('error', () => {});
child.on('exit', (code, signal) => process.stdout.write('', () => process.exit(code == null ? (signal ? 1 : 0) : code)));

const lignes = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
lignes.on('line', (l) => {
  if (!l.trim()) return;
  let m; try { m = JSON.parse(l); } catch { return; }
  if (m && typeof m === 'object' && child.connected) { try { child.send(m); } catch {} }
});
lignes.on('close', arreter);
process.on('exit', arreter);

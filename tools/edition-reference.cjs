#!/usr/bin/env node
// Référence pour l'édition de sauvegarde de Diamond : applique les modifications de la version classique
// (SaveEditor.applyToText, src/save-editor.js + src/save-tools.js) à des sauvegardes d'essai et écrit le résultat
// attendu dans diamond/fonctionnalites/atelier/essais/edition-attendue.json. Le test Rust (edition.rs) doit
// produire exactement le même texte et le même compte rendu.
// Usage : node tools/edition-reference.cjs
//         node tools/edition-reference.cjs --sauvegarde <game.sii en texte clair> --sortie <attendu.json>
//   (vraie sauvegarde : mêmes cas sur ce fichier ; puis, dans diamond/ :
//    TCH_EDITION_ATTENDUE=<attendu.json> cargo test -p tch-atelier vraie_sauvegarde -- --ignored)
'use strict';
const fs = require('fs');
const path = require('path');
const { SaveEditor } = require('../src/save-editor');
const T = require('../src/save-tools');

const racine = path.resolve(__dirname, '..');
const SAVE = fs.readFileSync(path.join(racine, 'diamond/fonctionnalites/atelier/essais/sauvegarde.sii'), 'utf8');
const ON_BUS = SAVE.replace(' vehicle: _nameless.400', ' vehicle: _nameless.960');
// Variante « car » : XP et compétences du DLC Coaches, arrêts de bus à découvrir
const CAR = SAVE
  .replace(' experience_points: 1000\n', ' experience_points: 1000\n bus_experience_points: 50\n long_duty: 0\n tight_schedule: 1\n satisfaction_increase: 0\n satisfaction_decrease: 2\n low_acceleration: 0\n ecodriving: 0\n')
  .replace(/\n}\n?$/, '\nbus_stop : bus_stop.paris.a {\n discovered: false\n}\nbus_stop : bus_stop.lyon.b {\n discovered: true\n}\nbus_stop : bus_stop.berlin.c {\n discovered: false\n}\n}\n');
const arg = (n) => { const i = process.argv.indexOf(n); return i > 0 ? process.argv[i + 1] : null; };
const vraie = arg('--sauvegarde');
const BASES = vraie ? { save: fs.readFileSync(vraie, 'utf8') } : { save: SAVE, onBus: ON_BUS, car: CAR };
const cam = T.parseCams('free;-100.5;20;3000.25;0.9;0;0.4;0;\n')[0];

const CAS = [
  ['economie', 'save', { xp: 5000, money: 123456, skills: { adr: 63, long_dist: 6, heavy: 3, fragile: 0, urgent: 6, mechanical: 2 }, visitAllCities: true }],
  ['car', 'car', { busXp: 4321, coachSkills: { long_duty: 3, tight_schedule: 2, satisfaction_increase: 1, satisfaction_decrease: 0, low_acceleration: 3, ecodriving: 1 }, discoverBusStops: true }],
  ['reparer-et-plein-de-tout', 'save', { repairAll: true, refuelAll: true }],
  ['lot-complet', 'save', { truckRepair: 'all', trailerRepair: 'all', truckFuel: { target: 'all', level: 1 }, cargoMass: { mass: 10000 }, unlockTrailer: true, garages: 6, unlockDealers: true }],
  ['actuel', 'save', { truckRepair: 'current', trailerRepair: 'current', truckFuel: { target: 'current', level: 2.5 } }],
  ['km-et-plaques', 'save', { truckKm: 123456, truckPlate: { text: 'TCH 2026', color: '#ff8a3d' }, trailerPlate: { text: 'REM-1' } }],
  ['changer-de-camion', 'save', { playerTruck: '_nameless.500' }],
  ['changer-de-remorque', 'save', { playerTrailer: '_nameless.700' }],
  ['pieces-et-badge', 'save', { truckEngine: '/def/vehicle/truck/scania.s_2016/engine/dc16_770.sii', truckTransmission: '/def/vehicle/truck/scania.s_2016/transmission/grso926r.sii', removeBadge: true }],
  ['cargaison-partout', 'save', { cargoMass: { mass: 30000, everywhere: true } }],
  ['cargaison-sans-esclave', 'save', { cargoMass: { mass: 5000, slaves: false }, trailerDefMass: { body: 7000, chassis: '' } }],
  ['grands-garages-et-agences', 'save', { garages: 3, unlockRecruitments: true }],
  ['teleportation', 'save', { teleport: cam }],
  ['car-conduit', 'onBus', { busRepair: 'current', busFuel: { target: 'all', level: 1 }, busKm: 10, busPlate: { text: 'CAR 1' } }],
  ['dollar-dans-la-plaque', 'save', { truckPlate: { text: 'A$&1' } }],
];

// Sur une vraie sauvegarde, les identifiants des cas d'essai n'existent pas : on garde les cas généraux, et un cas
// qui échoue en JS est noté (le Rust doit alors échouer aussi).
const out = { bases: BASES, cas: CAS.filter(([, base]) => BASES[base]).map(([nom, base, edits]) => {
  try { const r = SaveEditor.applyToText(BASES[base], edits); return { nom, base, edits, text: r.text, report: r.report }; }
  catch (e) { if (!vraie) throw e; return { nom, base, edits, error: e.message }; }
}) };
const cible = arg('--sortie') || path.join(racine, 'diamond/fonctionnalites/atelier/essais/edition-attendue.json');
fs.writeFileSync(cible, JSON.stringify(out, null, 1) + '\n');
console.log(`${out.cas.length} cas écrits dans ${path.relative(racine, cible)}`);

#!/usr/bin/env node
// Report des changements faits dans l'appli (Paramètres → Avancé → Tableau de bord du développement,
// bouton « Exporter mes changements ») dans diamond/TABLEAU-DE-BORD.md. Sans dépendance.
//
//   node tools/tableau-sync.mjs <tableau-modifs.json>              → résumé seulement, rien n'est modifié
//   node tools/tableau-sync.mjs <tableau-modifs.json> --appliquer  → écrit le fichier (conflits laissés intacts)
//   option --fichier <chemin> : autre tableau de bord (essais sur une copie)
//
// RÈGLE DES IDENTIFIANTS — écrite à l'identique dans diamond/coquille/build.rs ; tests/tableau.test.js compare les deux.
// 1. Élément = ligne qui commence (espaces de tête ignorés) par « - [x] », « - [~] » ou « - [ ] ».
//    Texte = la suite de la ligne, sans le commentaire « <!-- id:… --> », espaces retirés aux deux bouts.
// 2. Si la ligne contient « <!-- id:xxx --> », l'identifiant est xxx (espaces retirés).
// 3. Sinon : source = le premier passage **en gras** du texte (s'il existe et n'est pas vide une fois normalisé),
//    sinon le texte entier. Normalisation : minuscules ; accents retirés par une table fixe
//    (àâäáãå→a ç→c éèêë→e îïíì→i ôöóòõ→o ùûüú→u ÿý→y ñ→n œ→oe æ→ae) ; tout caractère hors a-z et 0-9 → « - » ;
//    tirets répétés fusionnés ; 60 premiers caractères ; tirets retirés aux deux bouts ; vide → « element ».
// 4. Identifiant déjà vu plus haut dans le fichier : suffixe « -2 », « -3 »… dans l'ordre du fichier.
// Sections : titres « ## » et « ### » (seulement celles qui ont au moins un élément) ; identifiant = normalisation
// du titre (étape 3), mêmes suffixes. Empreinte = FNV-1a 64 bits des octets du fichier, en hexadécimal (16 chiffres).
//
// Quand une modification changerait l'identifiant calculé d'une ligne (texte modifié, note ajoutée), le script
// ajoute « <!-- id:ancien --> » en fin de ligne : l'élément garde son identifiant (et les changements suivants le retrouvent).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ACCENTS = { à: 'a', â: 'a', ä: 'a', á: 'a', ã: 'a', å: 'a', ç: 'c', é: 'e', è: 'e', ê: 'e', ë: 'e', î: 'i', ï: 'i', í: 'i', ì: 'i',
  ô: 'o', ö: 'o', ó: 'o', ò: 'o', õ: 'o', ù: 'u', û: 'u', ü: 'u', ú: 'u', ÿ: 'y', ý: 'y', ñ: 'n', œ: 'oe', æ: 'ae' };

export function normaliser(s) {
  let brut = '';
  for (const c of String(s).toLowerCase()) brut += ACCENTS[c] || (/[a-z0-9]/.test(c) ? c : '-');
  return brut.replace(/-+/g, '-').slice(0, 60).replace(/^-+|-+$/g, '');
}
const ouElement = (s) => s || 'element';
function unique(vus, base) {
  let id = base, n = 2;
  while (vus.has(id)) id = `${base}-${n++}`;
  vus.add(id);
  return id;
}
export function empreinte(octets) {
  let h = 0xcbf29ce484222325n;
  for (const o of octets) { h ^= BigInt(o); h = (h * 0x100000001b3n) & 0xffffffffffffffffn; }
  return h.toString(16).padStart(16, '0');
}
// Une ligne d'élément → { etat, texte, explicite } ou null.
export function lireLigne(ligne) {
  const l = ligne.replace(/^\s+/, '');
  const m = /^- \[([x~ ])\] /.exec(l); if (!m) return null;
  let corps = l.slice(6), explicite = null;
  const debut = corps.indexOf('<!--');
  if (debut >= 0) {
    const fin = corps.indexOf('-->', debut);
    if (fin >= 0) {
      const dedans = corps.slice(debut + 4, fin).trim();
      if (dedans.startsWith('id:')) { explicite = dedans.slice(3).trim(); corps = corps.slice(0, debut) + corps.slice(fin + 3); }
    }
  }
  return { etat: m[1], texte: corps.trim(), explicite };
}
export function idCalcule(texte) {
  const a = texte.indexOf('**'), b = a >= 0 ? texte.indexOf('**', a + 2) : -1;
  const gras = b >= 0 ? normaliser(texte.slice(a + 2, b)) : '';
  return gras || ouElement(normaliser(texte));
}

// Même sortie que build.rs, plus l'index (0-based) de chaque ligne : { version, empreinte, sections }.
export function analyser(source) {
  const octets = Buffer.isBuffer(source) ? source : Buffer.from(source, 'utf8');
  const texte = octets.toString('utf8');
  const sections = [], idsEl = new Set(), idsSec = new Set();
  let parent = '', courante = null;
  const fermer = () => {
    if (!courante || !courante.elements.length) return;
    sections.push({ id: unique(idsSec, ouElement(normaliser(courante.titre))), titre: courante.titre, niveau: courante.niveau,
      parent: courante.niveau === 3 && courante.parent ? courante.parent : null, elements: courante.elements });
  };
  texte.split(/\r?\n/).forEach((ligne, i) => {
    const niveau = ligne.startsWith('## ') ? 2 : ligne.startsWith('### ') ? 3 : 0;
    if (niveau) {
      fermer();
      const titre = ligne.slice(niveau + 1).trim();
      if (niveau === 2) parent = titre;
      courante = { titre, niveau, parent, elements: [] };
      return;
    }
    const e = lireLigne(ligne); if (!e) return;
    const id = unique(idsEl, e.explicite != null ? e.explicite : idCalcule(e.texte));
    if (!courante) courante = { titre: 'Début', niveau: 2, parent: '', elements: [] };
    courante.elements.push({ id, etat: e.etat, texte: e.texte, ligne: i + 1 });
  });
  fermer();
  return { version: 1, empreinte: empreinte(octets), sections };
}

const MOIS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre'];
export function dateFr(iso) {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(iso || ''));
  if (!m) return String(iso || '').slice(0, 10);
  const j = Number(m[3]);
  return `${j === 1 ? '1er' : j} ${MOIS[Number(m[2]) - 1]} ${m[1]}`;
}
const coche = (etat) => etat === 'x' || etat === '~';

// Prépare le report : { resume: [{action, id, section, texte, detail}], conflits: [{…, raison}], deja: […], baseChangee, lignes }
// Les conflits sont calculés sur le fichier AVANT tout changement.
export function preparer(source, modifs) {
  const tab = analyser(source);
  const texte = (Buffer.isBuffer(source) ? source : Buffer.from(source, 'utf8')).toString('utf8');
  const fin = texte.includes('\r\n') ? '\r\n' : '\n';
  const lignes = texte.split(/\r?\n/);
  const parId = new Map(), secParId = new Map();
  for (const s of tab.sections) { secParId.set(s.id, s); for (const e of s.elements) parId.set(e.id, { ...e, section: s }); }
  const liste = Array.isArray(modifs && modifs.modifs) ? modifs.modifs : [];
  const resume = [], conflits = [], deja = [];
  const ajouts = new Map();      // id d'ajout → { section, texte, etat, note }
  const ajoutsVus = new Set();   // ajouts déjà présents, retirés ou refusés : leurs changements suivants sont ignorés
  const changes = new Map();     // id d'élément existant → { texte?, note?, etat?, retrait? }
  const titreSec = (id) => (secParId.get(id) || {}).titre || id;
  for (const m of liste) {
    if (!m || typeof m.id !== 'string' || typeof m.action !== 'string') { conflits.push({ ...m, raison: 'changement illisible' }); continue; }
    if (m.action === 'ajout') {
      ajoutsVus.add(m.id);
      const sec = secParId.get(m.section);
      const t = String(m.valeur || '').trim();
      if (!t) { conflits.push({ ...m, raison: 'ligne vide' }); continue; }
      if (!sec) { conflits.push({ ...m, raison: `section introuvable (${m.section})` }); continue; }
      if (tab.sections.some(s => s.elements.some(e => e.texte === t || e.texte.startsWith(t + ' — Note de Charles')))) { deja.push({ ...m, raison: 'cette ligne existe déjà' }); continue; }
      ajouts.set(m.id, { section: sec, texte: t, etat: ' ', note: null });
      continue;
    }
    if (ajouts.has(m.id)) {      // changement sur une ligne ajoutée dans l'appli
      const a = ajouts.get(m.id);
      if (m.action === 'coche') a.etat = 'x'; else if (m.action === 'decoche') a.etat = ' ';
      else if (m.action === 'note') a.note = { texte: String(m.valeur || '').trim(), date: m.date };
      else if (m.action === 'texte') a.texte = String(m.valeur || '').trim();
      else if (m.action === 'retrait') ajouts.delete(m.id);
      continue;
    }
    if (ajoutsVus.has(m.id)) continue;
    const el = parId.get(m.id);
    if (!el) { conflits.push({ ...m, section: titreSec(m.section), raison: 'élément introuvable dans le tableau de bord' }); continue; }
    if (m.avant != null && m.avant !== el.texte) { conflits.push({ ...m, section: el.section.titre, texte: el.texte, raison: 'texte changé depuis l’export (« avant » ≠ texte actuel)' }); continue; }
    const c = changes.get(m.id) || {};
    const info = { action: m.action, id: m.id, section: el.section.titre, texte: el.texte };
    switch (m.action) {
      case 'coche': if (el.etat === 'x') { deja.push({ ...info, raison: 'déjà cochée' }); continue; } c.etat = 'x'; break;
      case 'decoche': if (el.etat === ' ') { deja.push({ ...info, raison: 'déjà à faire' }); continue; } c.etat = ' '; break;
      case 'note': {
        const n = String(m.valeur || '').trim(); if (!n) continue;
        if (el.texte.includes(n)) { deja.push({ ...info, raison: 'note déjà présente' }); continue; }
        c.note = { texte: n, date: m.date }; info.detail = n; break;
      }
      case 'texte': {
        const t = String(m.valeur || '').trim(); if (!t) { conflits.push({ ...info, raison: 'texte vide' }); continue; }
        if (t === el.texte) { deja.push({ ...info, raison: 'texte déjà identique' }); continue; }
        c.texte = t; info.detail = t; break;
      }
      case 'retrait': if (/^~~[\s\S]*~~$/.test(el.texte)) { deja.push({ ...info, raison: 'déjà barrée' }); continue; } c.retrait = true; break;
      default: conflits.push({ ...info, raison: `action inconnue (${m.action})` }); continue;
    }
    changes.set(m.id, c);
    resume.push(info);
  }
  for (const [id, a] of ajouts) resume.push({ action: 'ajout', id, section: a.section.titre, texte: `[${a.etat}] ${a.texte}`, detail: a.note ? 'note : ' + a.note.texte : undefined });
  return { tab, lignes, fin, resume, conflits, deja, changes, ajouts, parId, baseChangee: !!(modifs && modifs.base && modifs.base !== tab.empreinte) };
}

const avecNote = (texte, note) => note ? `${texte} — Note de Charles (${dateFr(note.date)}) : ${note.texte}` : texte;

// Applique ce qui a été préparé et renvoie le nouveau contenu (texte).
export function appliquer(prep) {
  const lignes = prep.lignes.slice();
  for (const [id, c] of prep.changes) {
    const el = prep.parId.get(id), i = el.ligne - 1;
    const avant = lignes[i], tete = /^\s*/.exec(avant)[0];
    const lu = lireLigne(avant);
    let texte = c.texte != null ? c.texte : lu.texte;
    texte = avecNote(texte, c.note);
    if (c.retrait) texte = `~~${texte}~~`;
    const etat = c.etat != null ? c.etat : lu.etat;
    // L'identifiant doit rester le même : commentaire explicite si le calcul donnerait autre chose.
    const garde = lu.explicite != null || idCalcule(texte) !== idCalcule(lu.texte) ? ` <!-- id:${lu.explicite != null ? lu.explicite : id} -->` : '';
    lignes[i] = `${tete}- [${etat}] ${texte}${garde}`;
  }
  // Ajouts : en fin de section (après son dernier élément), dans l'ordre de l'export ; de bas en haut pour garder les index.
  const parSection = new Map();
  for (const a of prep.ajouts.values()) {
    const fin = a.section.elements[a.section.elements.length - 1].ligne;   // 1-based → on insère après
    if (!parSection.has(fin)) parSection.set(fin, []);
    parSection.get(fin).push(`- [${a.etat}] ${avecNote(a.texte, a.note)}`);
  }
  for (const fin of [...parSection.keys()].sort((x, y) => y - x)) lignes.splice(fin, 0, ...parSection.get(fin));
  return lignes.join(prep.fin);
}

const NOMS = { coche: 'À cocher', decoche: 'À décocher', note: 'Notes à ajouter', texte: 'Textes modifiés', ajout: 'Lignes ajoutées', retrait: 'À retirer (barrées)' };
export function resumeTexte(prep) {
  const out = [];
  const court = (t) => { t = String(t || ''); return t.length > 90 ? t.slice(0, 89) + '…' : t; };
  if (prep.baseChangee) out.push('Attention : le tableau de bord a changé depuis l’export (empreinte différente). Les éléments sont retrouvés par leur identifiant.', '');
  for (const a of Object.keys(NOMS)) {
    const l = prep.resume.filter(r => r.action === a); if (!l.length) continue;
    out.push(`${NOMS[a]} (${l.length}) :`);
    for (const r of l) out.push(`  • [${r.section}] ${r.id} — ${court(r.texte)}${r.detail && a !== 'ajout' ? `\n      → ${court(r.detail)}` : r.detail ? `\n      ${court(r.detail)}` : ''}`);
    out.push('');
  }
  if (prep.deja.length) { out.push(`Déjà pris en compte (${prep.deja.length}) :`); for (const r of prep.deja) out.push(`  • ${r.id} (${r.action}) : ${r.raison}`); out.push(''); }
  if (prep.conflits.length) { out.push(`CONFLITS, laissés intacts (${prep.conflits.length}) :`); for (const r of prep.conflits) out.push(`  ✗ ${r.id || '?'} (${r.action || '?'}) : ${r.raison}${r.avant != null && r.texte != null && r.avant !== r.texte ? `\n      export : ${court(r.avant)}\n      actuel : ${court(r.texte)}` : ''}`); out.push(''); }
  if (!prep.resume.length && !prep.conflits.length) out.push('Rien à reporter.');
  return out.join('\n');
}

function principal(argv) {
  const args = argv.slice(2);
  const appliquerOui = args.includes('--appliquer');
  const iF = args.indexOf('--fichier');
  const racine = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const cible = iF >= 0 ? path.resolve(args[iF + 1] || '') : path.join(racine, 'diamond', 'TABLEAU-DE-BORD.md');
  const fichier = args.find((a, i) => !a.startsWith('--') && !(iF >= 0 && i === iF + 1));
  if (!fichier) { console.error('Utilisation : node tools/tableau-sync.mjs <tableau-modifs.json> [--appliquer] [--fichier <TABLEAU-DE-BORD.md>]'); return 1; }
  let modifs;
  try { modifs = JSON.parse(fs.readFileSync(fichier, 'utf8')); } catch (e) { console.error(`Fichier de changements illisible : ${e.message}`); return 1; }
  if (!modifs || modifs.version !== 1 || !Array.isArray(modifs.modifs)) { console.error('Ce fichier n’est pas un export du tableau de bord (version 1).'); return 1; }
  const prep = preparer(fs.readFileSync(cible), modifs);
  console.log(`Tableau de bord : ${path.relative(process.cwd(), cible) || cible}\n`);
  console.log(resumeTexte(prep));
  if (!appliquerOui) { console.log('\nAperçu seulement : rien n’a été modifié. Ajoute --appliquer pour écrire le fichier.'); return 0; }
  if (!prep.resume.length) { console.log('\nRien à écrire.'); return 0; }
  const tmp = cible + '.tmp';
  fs.writeFileSync(tmp, appliquer(prep));
  fs.renameSync(tmp, cible);
  console.log(`\nÉcrit : ${prep.resume.length} changement(s) reporté(s)${prep.conflits.length ? `, ${prep.conflits.length} conflit(s) laissé(s) intact(s)` : ''}.`);
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = principal(process.argv);

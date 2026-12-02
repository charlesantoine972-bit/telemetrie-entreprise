/* Paramètres → Avancé → « Tableau de bord du développement » (visible seulement en mode développeur).
   - Le tableau d'origine est diamond/TABLEAU-DE-BORD.md, converti à la compilation (diamond/coquille/build.rs) et
     injecté par Diamond dans window.TCH_TABLEAU ; la version classique ne l'a pas (« Disponible dans Diamond »).
   - Les changements de Charles sont une SURCOUCHE gardée sur ce PC (store, clé « tableau.modifs ») : le tableau
     d'origine n'est jamais modifié ici. « Exporter mes changements » donne un fichier que
     tools/tableau-sync.mjs reporte dans le vrai fichier.
   - Tout est fabriqué avec createElement / textContent (pbEl) : aucun innerHTML. */

const TDB_CLE = 'tableau.modifs';
const tdbTableau = () => (typeof window !== 'undefined' && window.TCH_TABLEAU && Array.isArray(window.TCH_TABLEAU.sections)) ? window.TCH_TABLEAU : null;
const tdbCoche = (etat) => etat === 'x' || etat === '~';
const tdbAujourdhui = () => { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };

/* ---------- Surcouche : lecture, calculs (fonctions pures, testées) ---------- */
function tdbVide(){ return { base: null, elements: {}, ajouts: [] }; }
function tdbLire(){
  const m = store.get(TDB_CLE, null);
  if (!m || typeof m !== 'object') return tdbVide();
  return { base: m.base || null, elements: (m.elements && typeof m.elements === 'object') ? m.elements : {}, ajouts: Array.isArray(m.ajouts) ? m.ajouts : [] };
}
function tdbEcrire(m){ store.set(TDB_CLE, m); }
const TDB_CHAMPS = ['coche', 'note', 'texte', 'retrait'];
function tdbIndex(tab){
  const ix = new Map();
  for (const s of (tab && tab.sections) || []) for (const e of s.elements) ix.set(e.id, { ...e, section: s.id });
  return ix;
}
// Ce champ de la surcouche est-il déjà dans le tableau d'origine (après une mise à jour) ?
function tdbDejaChamp(orig, champ, o){
  if (!orig) return true;                                          // élément disparu du tableau
  const avecNote = (t) => orig.texte === t || orig.texte.startsWith(t + ' — Note de Charles');
  switch (champ) {
    case 'coche': return tdbCoche(orig.etat) === !!o.coche;
    case 'note': return orig.texte.includes(String(o.note));
    case 'texte': return avecNote(String(o.texte));
    case 'retrait': return /^~~[\s\S]*~~/.test(orig.texte);
  }
  return false;
}
function tdbAjoutDeja(tab, a){
  for (const s of (tab && tab.sections) || []) for (const e of s.elements) if (e.texte === a.texte || e.texte.startsWith(a.texte + ' — Note de Charles')) return true;
  return false;
}
// Liste de tout ce qui est déjà pris en compte : [{ id, champ }] (champ null = ligne ajoutée entière).
function tdbDejaPris(tab, m){
  const ix = tdbIndex(tab), out = [];
  for (const [id, o] of Object.entries(m.elements)) for (const c of TDB_CHAMPS) if (c in o && tdbDejaChamp(ix.get(id), c, o)) out.push({ id, champ: c });
  for (const a of m.ajouts) if (tdbAjoutDeja(tab, a)) out.push({ id: a.id, champ: null });
  return out;
}
function tdbEffacerDeja(tab, m){
  for (const d of tdbDejaPris(tab, m)) {
    if (d.champ === null) { m.ajouts = m.ajouts.filter(a => a.id !== d.id); continue; }
    const o = m.elements[d.id]; if (!o) continue;
    delete o[d.champ]; if (o.dates) delete o.dates[d.champ];
    if (!TDB_CHAMPS.some(c => c in o)) delete m.elements[d.id];
  }
  return m;
}
// Change un champ d'un élément d'origine ; revenir à la valeur d'origine efface le champ.
function tdbChanger(tab, m, id, champ, valeur, date){
  const orig = tdbIndex(tab).get(id); if (!orig) return m;
  const o = m.elements[id] || { section: orig.section, avant: orig.texte, dates: {} };
  const egal = champ === 'coche' ? tdbCoche(orig.etat) === !!valeur : champ === 'texte' ? valeur === orig.texte : champ === 'note' ? !valeur : !valeur;
  if (egal) { delete o[champ]; delete o.dates[champ]; } else { o[champ] = valeur; o.dates[champ] = date || tdbAujourdhui(); }
  if (TDB_CHAMPS.some(c => c in o)) { o.avant = orig.texte; m.elements[id] = o; } else delete m.elements[id];
  if (!m.base && tab) m.base = tab.empreinte;
  return m;
}
// État affiché d'un élément d'origine (surcouche appliquée, sauf ce qui est déjà pris en compte).
function tdbEffectif(e, o){
  const r = { etat: e.etat, texte: e.texte, note: '', retrait: false, modifie: false, deja: [] };
  if (!o) return r;
  for (const c of TDB_CHAMPS) {
    if (!(c in o)) continue;
    if (tdbDejaChamp(e, c, o)) { r.deja.push(c); continue; }
    r.modifie = true;
    if (c === 'coche') r.etat = o.coche ? 'x' : ' ';
    else if (c === 'texte') r.texte = o.texte;
    else if (c === 'note') r.note = o.note;
    else if (c === 'retrait') r.retrait = true;
  }
  return r;
}
function tdbCompter(tab, m){
  const n = { x: 0, '~': 0, ' ': 0 };
  for (const s of (tab && tab.sections) || []) for (const e of s.elements) { const r = tdbEffectif(e, m.elements[e.id]); if (!r.retrait) n[r.etat]++; }
  for (const a of m.ajouts) n[a.coche ? 'x' : ' ']++;
  return n;
}
const tdbPluriel = (n, un, plusieurs) => `${n} ${n > 1 ? plusieurs : un}`;
function tdbCompteurTexte(n){ return `${tdbPluriel(n.x, 'fait', 'faits')} · ${n['~']} pas publié${n['~'] > 1 ? 's' : ''} · ${n[' ']} à faire`; }
// Fichier d'export : { version: 1, base, modifs: [{ id, section, action, valeur, avant, date }] }
function tdbExport(tab, m){
  const modifs = [];
  for (const [id, o] of Object.entries(m.elements)) {
    const d = (c) => (o.dates && o.dates[c]) || tdbAujourdhui();
    const base = { id, section: o.section, avant: o.avant };
    if ('texte' in o) modifs.push({ ...base, action: 'texte', valeur: o.texte, date: d('texte') });
    if ('note' in o) modifs.push({ ...base, action: 'note', valeur: o.note, date: d('note') });
    if ('coche' in o) modifs.push({ ...base, action: o.coche ? 'coche' : 'decoche', valeur: !!o.coche, date: d('coche') });
    if ('retrait' in o) modifs.push({ ...base, action: 'retrait', valeur: null, date: d('retrait') });
  }
  for (const a of m.ajouts) {
    const base = { id: a.id, section: a.section, avant: null };
    modifs.push({ ...base, action: 'ajout', valeur: a.texte, date: a.date });
    if (a.coche) modifs.push({ ...base, action: 'coche', valeur: true, date: a.date });
    if (a.note) modifs.push({ ...base, action: 'note', valeur: a.note, date: a.date });
  }
  return { version: 1, base: tab ? tab.empreinte : null, modifs };
}
const tdbNbChangements = (m) => Object.values(m.elements).reduce((n, o) => n + TDB_CHAMPS.filter(c => c in o).length, 0) + m.ajouts.length;

/* ---------- Mise en forme : **gras**, `code`, ~~barré~~ (éléments, jamais de HTML) ---------- */
function tdbTexte(t){
  const f = document.createDocumentFragment();
  for (const p of String(t).split(/(\*\*[^*]+\*\*|`[^`]+`|~~[^~]+~~)/)) {
    if (!p) continue;
    if (/^\*\*[^*]+\*\*$/.test(p)) f.append(pbEl('b', { text: p.slice(2, -2) }));
    else if (/^`[^`]+`$/.test(p)) f.append(pbEl('code', { text: p.slice(1, -1) }));
    else if (/^~~[^~]+~~$/.test(p)) f.append(pbEl('s', { text: p.slice(2, -2) }));
    else f.append(document.createTextNode(p));
  }
  return f;
}
const tdbCourt = (t) => { const s = String(t).replace(/\*\*|`|~~/g, ''); return s.length > 60 ? s.slice(0, 59) + '…' : s; };

/* ---------- Fenêtre ---------- */
let tdbFiltre = 'tout', tdbEdition = null, tdbRetour = null, tdbFiges = [];
// Bouton qui reprend le focus quand une édition se ferme
const tdbCleRetour = (ed) => ed.champ === 'ajout' ? 'ajouter:' + ed.id.slice('ajout:'.length) : ed.id + ':' + ed.champ;
const tdbFermes = new Set();          // sections repliées (le temps de la session)

function tdbGroupe(){
  const tab = tdbTableau(), dev = !!store.get('pbDev', false);
  const g = plGroupe('Tableau de bord du développement', [
    plLigne('Ce qui est fait, ce qui reste à faire', tab
      ? 'Le tableau de bord de cette version de Diamond. Tu peux cocher, annoter, modifier et ajouter des lignes : tes changements restent sur ce PC jusqu’à ce que tu les exportes.'
      : 'Disponible dans Diamond.', [plInfo('', 'tdbMsg'),
      plBouton('Ouvrir le tableau de bord', () => tdbOuvrir(), { off: !tab, id: 'tdbOuvrir' })], { off: !tab }),
  ]);
  g.id = 'tdbGroupe'; g.setAttribute('data-mode-dev', '');
  g.classList.toggle('hidden', !dev);
  return g;
}

function tdbOuvrir(){
  const tab = tdbTableau(); if (!tab) return;
  let f = document.getElementById('tdbFenetre');
  if (!f) {
    f = pbEl('div', { id: 'tdbFenetre', class: 'tdb-voile hidden', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'tdbTitre' });
    f.append(pbEl('div', { class: 'tdb-boite' }));
    f.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || !document.getElementById('modal').classList.contains('hidden')) return;
      e.preventDefault();
      if (tdbEdition) { const cle = tdbCleRetour(tdbEdition); tdbEdition = null; tdbRendre(cle); } else tdbFermer();
    });
    f.addEventListener('click', (e) => { if (e.target === f) tdbFermer(); });
    document.body.append(f);
  }
  tdbRetour = document.activeElement;
  tdbFiges = [...document.body.children].filter(x => x !== f && x.id !== 'modal' && !x.inert && !/^(SCRIPT|STYLE|TEMPLATE)$/.test(x.tagName) && !x.contains(document.getElementById('modal')) && !x.contains(document.getElementById('srLive')));
  tdbFiges.forEach(x => { x.inert = true; });
  f.classList.remove('hidden');
  tdbEdition = null;
  tdbRendre('fermer');
  announce('Tableau de bord ouvert. ' + tdbCompteurTexte(tdbCompter(tab, tdbLire())) + '.');
}
function tdbFermer(){
  const f = document.getElementById('tdbFenetre'); if (!f) return;
  f.classList.add('hidden'); tdbFiges.forEach(x => { x.inert = false; }); tdbFiges = []; tdbEdition = null;
  if (tdbRetour && tdbRetour.focus) tdbRetour.focus();
}
function tdbSauver(m, phrase, cle){ tdbEcrire(m); tdbRendre(cle); if (phrase) announce(phrase); }

function tdbTelecharger(){
  const tab = tdbTableau(), m = tdbLire();
  if (!tdbNbChangements(m)) { announce('Aucun changement à exporter.'); return; }
  const nom = `tableau-modifs-${tdbAujourdhui()}.json`;
  const msg0 = document.getElementById('tdbExportMsg');
  // Diamond : vraie boîte « Enregistrer sous » (un téléchargement blob: n'est pas garanti dans la fenêtre Tauri)
  if (window.tel && window.tel.locaux && typeof window.tel.locaux.exporterTableau === 'function') {
    window.tel.locaux.exporterTableau(JSON.stringify(tdbExport(tab, m), null, 2) + '\n').then(r => {
      if (!r || !r.ok) { const e = (r && r.error) || 'Export impossible.'; if (msg0) msg0.textContent = e; announce(e); return; }
      if (!r.data) return;   // fenêtre fermée sans choisir
      const f = r.data.fichier || nom;
      if (msg0) msg0.textContent = `Fichier « ${f} » enregistré. Pour le reporter : node tools/tableau-sync.mjs ${f}`;
      announce(`Changements exportés dans le fichier ${f}.`);
    });
    return;
  }
  const url = URL.createObjectURL(new Blob([JSON.stringify(tdbExport(tab, m), null, 2) + '\n'], { type: 'application/json' }));
  const a = pbEl('a', { href: url, download: nom, class: 'hidden' });
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
  const msg = document.getElementById('tdbExportMsg');
  if (msg) msg.textContent = `Fichier « ${nom} » téléchargé. Pour le reporter : node tools/tableau-sync.mjs ${nom}`;
  announce(`Changements exportés dans le fichier ${nom}.`);
}

// Bouton d'action d'un élément (cle = id:rôle, pour remettre le focus après un nouveau rendu)
function tdbAction(texte, libelle, cle, onclick, o = {}){
  const b = pbEl('button', { type: 'button', class: 'btn tdb-petit' + (o.danger ? ' pb-danger' : ''), 'aria-label': libelle, 'data-cle': cle, text: texte });
  b.addEventListener('click', onclick);
  return b;
}
function tdbFormulaire(id, champ, titre, valeur, aide, enregistrer){
  const zone = pbEl('textarea', { id: 'tdbChamp', rows: champ === 'note' ? '2' : '3', class: 'tdb-champ' });
  zone.value = valeur || '';
  const form = pbEl('form', { class: 'tdb-form', 'aria-label': titre },
    pbEl('label', { for: 'tdbChamp', text: titre }), zone, aide ? pbEl('span', { class: 'tdb-aide', text: aide }) : null);
  const ok = pbEl('button', { type: 'submit', class: 'btn primary tdb-petit', text: 'Enregistrer' });
  const non = pbEl('button', { type: 'button', class: 'btn tdb-petit', text: 'Annuler' });
  non.addEventListener('click', () => { tdbEdition = null; tdbRendre(tdbCleRetour({ id, champ })); });
  form.addEventListener('submit', (e) => { e.preventDefault(); enregistrer(zone.value.replace(/\s+/g, ' ').trim()); });
  zone.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); form.requestSubmit(); } });
  form.append(pbEl('div', { class: 'tdb-form-boutons' }, ok, non));
  return form;
}

function tdbLigne(tab, m, e, ajout){
  const o = ajout ? null : m.elements[e.id];
  const r = ajout ? { etat: e.coche ? 'x' : ' ', texte: e.texte, note: e.note || '', retrait: false, modifie: true, deja: tdbAjoutDeja(tab, e) ? ['ajout'] : [] } : tdbEffectif(e, o);
  const li = pbEl('li', { class: 'tdb-el' + (r.modifie ? ' tdb-modifie' : '') + (r.retrait ? ' tdb-retire' : ''), 'data-id': e.id });
  const idCase = 'tdbc-' + e.id;
  const cb = pbEl('input', { type: 'checkbox', id: idCase, 'data-cle': e.id + ':case', checked: tdbCoche(r.etat) });
  const court = tdbCourt(r.texte);
  cb.addEventListener('change', () => {
    const mm = tdbLire();
    if (ajout) { const a = mm.ajouts.find(x => x.id === e.id); if (a) a.coche = cb.checked; }
    else tdbChanger(tab, mm, e.id, 'coche', cb.checked);
    tdbSauver(mm, (cb.checked ? 'Marqué fait : ' : 'Marqué à faire : ') + court + '.', e.id + ':case');
  });
  const lab = pbEl('label', { for: idCase, class: 'tdb-texte' }); lab.append(tdbTexte(r.texte));
  const tete = pbEl('div', { class: 'tdb-ligne' }, cb, lab);
  const marques = pbEl('div', { class: 'tdb-marques' });
  if (r.etat === '~') marques.append(pbEl('span', { class: 'tdb-marque tdb-marque-attente', text: 'pas publié' }));
  if (ajout) marques.append(pbEl('span', { class: 'tdb-marque tdb-marque-toi', text: 'ajouté par toi' }));
  else if (r.modifie) marques.append(pbEl('span', { class: 'tdb-marque tdb-marque-toi', text: 'modifié par toi' }));
  if (r.retrait) marques.append(pbEl('span', { class: 'tdb-marque tdb-marque-retrait', text: 'à retirer' }));
  if (r.deja.length) marques.append(pbEl('span', { class: 'tdb-marque tdb-marque-deja', text: 'déjà pris en compte' }));
  if (marques.childNodes.length) tete.append(marques);
  li.append(tete);
  if (r.note) li.append(pbEl('p', { class: 'tdb-note' }, pbEl('b', { text: 'Ta note : ' }), document.createTextNode(r.note)));
  const enEdition = tdbEdition && tdbEdition.id === e.id ? tdbEdition.champ : null;
  if (enEdition === 'note') {
    li.append(tdbFormulaire(e.id, 'note', 'Note sur « ' + court + ' »', r.note, 'Laisse vide pour retirer la note.', (v) => {
      const mm = tdbLire();
      if (ajout) { const a = mm.ajouts.find(x => x.id === e.id); if (a) { if (v) a.note = v; else delete a.note; } }
      else tdbChanger(tab, mm, e.id, 'note', v || '');
      tdbEdition = null; tdbSauver(mm, v ? 'Note enregistrée.' : 'Note retirée.', e.id + ':note');
    }));
  } else if (enEdition === 'texte') {
    li.append(tdbFormulaire(e.id, 'texte', 'Texte de la ligne', r.texte, 'Mise en forme possible : **gras**, `code`.', (v) => {
      if (!v) { announce('Le texte ne peut pas être vide.'); return; }
      const mm = tdbLire();
      if (ajout) { const a = mm.ajouts.find(x => x.id === e.id); if (a) a.texte = v; }
      else tdbChanger(tab, mm, e.id, 'texte', v);
      tdbEdition = null; tdbSauver(mm, 'Texte modifié.', e.id + ':texte');
    }));
  }
  const actions = pbEl('div', { class: 'tdb-actions' });
  actions.append(
    tdbAction(r.note ? 'Modifier la note' : 'Ajouter une note', (r.note ? 'Modifier la note : ' : 'Ajouter une note : ') + court, e.id + ':note', () => { tdbEdition = { id: e.id, champ: 'note' }; tdbRendre(); }),
    tdbAction('Modifier le texte', 'Modifier le texte : ' + court, e.id + ':texte', () => { tdbEdition = { id: e.id, champ: 'texte' }; tdbRendre(); }));
  if (ajout) {
    actions.append(tdbAction('Supprimer', 'Supprimer la ligne ajoutée : ' + court, e.id + ':retrait', async () => {
      if (!await ask('Supprimer cette ligne ?', 'La ligne que tu as ajoutée sera supprimée de tes changements.', 'Supprimer')) return;
      const mm = tdbLire(); mm.ajouts = mm.ajouts.filter(x => x.id !== e.id); tdbSauver(mm, 'Ligne supprimée.', 'ajouter:' + e.section);
    }, { danger: true }));
  } else {
    actions.append(tdbAction(r.retrait ? 'Garder' : 'Retirer', (r.retrait ? 'Garder la ligne : ' : 'Marquer à retirer : ') + court, e.id + ':retrait', () => {
      const mm = tdbLire(); tdbChanger(tab, mm, e.id, 'retrait', !r.retrait);
      tdbSauver(mm, r.retrait ? 'Ligne gardée.' : 'Ligne marquée à retirer (elle sera barrée dans le fichier).', e.id + ':retrait');
    }, { danger: !r.retrait }));
    if (o) actions.append(tdbAction('Annuler mes changements', 'Annuler mes changements : ' + court, e.id + ':annuler', () => {
      const mm = tdbLire(); delete mm.elements[e.id]; tdbSauver(mm, 'Changements annulés pour cette ligne.', e.id + ':case');
    }));
  }
  if (!enEdition) li.append(actions);
  return { li, etat: r.etat };
}

function tdbRendre(focusCle){
  const tab = tdbTableau(), f = document.getElementById('tdbFenetre'); if (!tab || !f) return;
  const m = tdbLire();
  const boite = f.querySelector('.tdb-boite');
  const actif = focusCle || (document.activeElement && document.activeElement.dataset && document.activeElement.dataset.cle);
  const defile = (boite.querySelector('.tdb-corps') || {}).scrollTop || 0;
  boite.replaceChildren();

  const fermer = pbEl('button', { type: 'button', class: 'btn', 'data-cle': 'fermer', text: 'Fermer' });
  fermer.addEventListener('click', tdbFermer);
  boite.append(pbEl('div', { class: 'tdb-tete' }, pbEl('h2', { id: 'tdbTitre', text: 'Tableau de bord du développement' }), fermer));
  boite.append(pbEl('p', { class: 'tdb-compteur', id: 'tdbCompteur', text: tdbCompteurTexte(tdbCompter(tab, m)) }));

  const filtre = plSegments('Afficher', [['tout', 'Tout'], ['afaire', 'À faire'], ['fait', 'Fait']], tdbFiltre, (v) => { tdbFiltre = v; tdbRendre('filtre:' + v); announce('Filtre : ' + ({ tout: 'tout', afaire: 'à faire', fait: 'fait' }[v]) + '.'); });
  filtre.querySelectorAll('button').forEach(b => b.setAttribute('data-cle', 'filtre:' + b.dataset.v));
  const nb = tdbNbChangements(m);
  const exp = pbEl('button', { type: 'button', class: 'btn primary', 'data-cle': 'exporter', disabled: !nb, text: 'Exporter mes changements' });
  exp.addEventListener('click', tdbTelecharger);
  const eff = pbEl('button', { type: 'button', class: 'btn pb-danger', 'data-cle': 'effacer', disabled: !nb, text: 'Effacer mes changements' });
  eff.addEventListener('click', async () => {
    if (!await ask('Effacer tes changements ?', `Tes ${nb} changement${nb > 1 ? 's' : ''} (cases, notes, textes, lignes ajoutées) seront effacés de ce PC. Exporte-les avant si tu veux les garder.`, 'Effacer')) return;
    tdbSauver(tdbVide(), 'Tes changements sont effacés.', 'fermer');
  });
  boite.append(pbEl('div', { class: 'tdb-outils' }, filtre,
    pbEl('span', { class: 'tdb-nb', text: nb ? tdbPluriel(nb, 'changement à toi', 'changements à toi') : 'Aucun changement' }), exp, eff));
  boite.append(pbEl('p', { class: 'tdb-aide', id: 'tdbExportMsg', role: 'status' }));

  const deja = tdbDejaPris(tab, m);
  if (deja.length || (m.base && m.base !== tab.empreinte)) {
    const bandeau = pbEl('div', { class: 'tdb-bandeau', role: 'note' });
    if (m.base && m.base !== tab.empreinte) bandeau.append(pbEl('p', { text: 'Le tableau de bord a été mis à jour depuis tes premiers changements.' }));
    if (deja.length) {
      bandeau.append(pbEl('p', { text: `${tdbPluriel(deja.length, 'changement est', 'changements sont')} déjà pris en compte dans cette version (marqués « déjà pris en compte », ou ligne disparue).` }));
      const b = pbEl('button', { type: 'button', class: 'btn', 'data-cle': 'deja', text: 'Effacer ce qui est déjà pris en compte' });
      b.addEventListener('click', () => { const mm = tdbEffacerDeja(tab, tdbLire()); mm.base = tab.empreinte; tdbSauver(mm, 'Changements déjà pris en compte effacés.', 'fermer'); });
      bandeau.append(b);
    }
    boite.append(bandeau);
  }

  const corps = pbEl('div', { class: 'tdb-corps' });
  const voir = (etat) => tdbFiltre === 'tout' || (tdbFiltre === 'fait' ? tdbCoche(etat) : etat === ' ');
  for (const s of tab.sections) {
    const lignes = [...s.elements.map(e => tdbLigne(tab, m, e, false)), ...m.ajouts.filter(a => a.section === s.id).map(a => tdbLigne(tab, m, a, true))];
    const visibles = lignes.filter(l => voir(l.etat));
    if (tdbFiltre !== 'tout' && !visibles.length) continue;
    const faits = lignes.filter(l => tdbCoche(l.etat)).length;
    const det = pbEl('details', { class: 'tdb-section', open: !tdbFermes.has(s.id) });
    det.addEventListener('toggle', () => { if (det.open) tdbFermes.delete(s.id); else tdbFermes.add(s.id); });
    const sum = pbEl('summary', { 'data-cle': 'section:' + s.id });
    if (s.parent) sum.append(pbEl('span', { class: 'tdb-parent', text: s.parent.replace(/\s*\(.*\)$/, '') + ' › ' }));
    sum.append(pbEl('span', { class: 'tdb-titre', text: s.titre }), pbEl('span', { class: 'tdb-avancement', text: ` ${faits} / ${lignes.length}` }));
    det.append(sum);
    const ul = pbEl('ul', { class: 'tdb-liste' });
    visibles.forEach(l => ul.append(l.li));
    det.append(ul);
    if (tdbEdition && tdbEdition.id === 'ajout:' + s.id) {
      det.append(tdbFormulaire('ajout:' + s.id, 'ajout', 'Nouvelle ligne dans « ' + s.titre + ' »', '', 'Elle sera ajoutée « à faire » en fin de section.', (v) => {
        if (!v) { announce('Écris le texte de la ligne.'); return; }
        const mm = tdbLire();
        mm.ajouts.push({ id: 'ajout-' + Date.now().toString(36), section: s.id, texte: v, coche: false, date: tdbAujourdhui() });
        if (!mm.base) mm.base = tab.empreinte;
        tdbEdition = null; tdbSauver(mm, 'Ligne ajoutée dans « ' + s.titre + ' ».', 'ajouter:' + s.id);
      }));
    } else {
      const aj = pbEl('button', { type: 'button', class: 'btn tdb-ajouter', 'data-cle': 'ajouter:' + s.id, 'aria-label': 'Ajouter une ligne dans « ' + s.titre + ' »', text: '+ Ajouter une ligne' });
      aj.addEventListener('click', () => { tdbEdition = { id: 'ajout:' + s.id, champ: 'ajout' }; tdbRendre(); });
      det.append(aj);
    }
    corps.append(det);
  }
  boite.append(corps);
  corps.scrollTop = defile;
  // Focus : le champ en cours d'édition, sinon le même bouton qu'avant le rendu, sinon « Fermer ».
  const champ = boite.querySelector('#tdbChamp');
  const cible = champ || (actif && [...boite.querySelectorAll('[data-cle]')].find(x => x.dataset.cle === actif && !x.disabled)) || fermer;
  cible.focus();
}

/* Paramètres « locaux » : les options des pages « Bientôt disponible » qui marchent sur ce PC, sans serveur.
   - bientot/ fabrique toujours les pages (données page-*.js) ; ce dossier les rend ensuite fonctionnelles :
     chaque fichier de page s'inscrit dans PL_PAGES, et construirePagesBientot() (appelée par app/demarrage.js)
     est enveloppée pour les brancher juste après leur construction, avant la recopie du menu.
   - Une option qui ne peut pas marcher proprement reste grisée, avec une phrase qui dit pourquoi.
   - Réglages de l'interface : `store` (commun/utilitaires.js). Réglages lus par le cœur Rust (Diamond) :
     window.tel.locaux.preferences() / setPreferences(). Chaque appel à window.tel est protégé.
   - Tout est fabriqué avec createElement / textContent (pbEl de bientot.js) : aucun innerHTML. */

const PL_PAGES = {};          // id de page → fonction qui la rend fonctionnelle
const PL_TICKS = [];          // fonctions appelées à chaque relevé du jeu (toutes les secondes)
const PL_DEMARRAGES = [];     // fonctions appelées une fois, après la construction des pages
const PL_OUVERTURES = {};     // id de page → fonction appelée à chaque ouverture de la page (tailles, listes)
const PL_DEFAUTS = {
  'notifs.actif': true, 'notifs.maj': true, 'notifs.pause': false, 'notifs.pauseAvance': '30-10', 'notifs.carburant': false,
  'notifs.carburantSeuil': 10, 'notifs.livraison': false, 'notifs.dnd': true, 'notifs.hud': false, 'notifs.hudDuree': 10,
  'notifs.vitesse': 'off', 'notifs.volumeAlertes': 70,
  'audio.sons': true, 'audio.volume': 80, 'audio.sonNotif': 'carillon', 'audio.annonces': false, 'audio.voix': '', 'audio.sortie': '', 'audio.baisser': true,
  'lr.date': 'jma', 'lr.nombres': 'fr', 'lr.heure': '24', 'lr.semaine': 'lundi',
  'gestion.profil.ets2': '', 'gestion.profil.ats': '', 'gestion.cloud': true, 'gestion.garder': 10,
  'donnees.export': 'tout', 'avance.diagReglages': false, 'maj.telechargerAuto': false,
};
function plGet(k){ return store.get(k, PL_DEFAUTS[k]); }
function plSet(k, v){ store.set(k, v); }
// Fonction du pont, ou null si cette version de l'appli ne l'a pas (version classique, navigateur).
function plTel(chemin){
  let o = typeof window !== 'undefined' ? window.tel : null;
  for (const k of chemin.split('.')) { if (!o) return null; o = o[k]; }
  return typeof o === 'function' ? o : null;
}
const plIndispo = () => (typeof HAS_APP !== 'undefined' && HAS_APP) ? 'Pas disponible dans cette version de l’appli : seulement dans Diamond.' : HORS_APPLI;
const plEstDiamond = () => typeof document !== 'undefined' && document.documentElement.dataset.edition === 'diamond';
function plTaille(o){
  const n = Number(o) || 0;
  if (n < 1024 * 1024) return Math.max(n ? 1 : 0, Math.round(n / 1024)).toLocaleString('fr-FR') + ' Ko';
  if (n < 1024 ** 3) return (n / 1048576).toLocaleString('fr-FR', { maximumFractionDigits: 1 }) + ' Mo';
  return (n / 1024 ** 3).toLocaleString('fr-FR', { maximumFractionDigits: 2 }) + ' Go';
}

/* ---------- Préférences lues par le cœur (Diamond) ---------- */
let plPrefs = null;
async function plPrefsCharger(){
  const f = plTel('locaux.preferences'); if (!f) return null;
  try { plPrefs = await f(); } catch { plPrefs = null; }
  return plPrefs;
}
async function plPrefsEcrire(patch){
  const f = plTel('locaux.setPreferences'); if (!f) return { ok: false, error: plIndispo() };
  try { const r = await f(patch); if (r && r.ok) plPrefs = r.data; return r || { ok: false, error: 'Réponse vide.' }; }
  catch (e) { return { ok: false, error: (e && e.message) || 'Enregistrement impossible.' }; }
}

/* ---------- Journal (Diamond) ---------- */
function tchJournal(niveau, texte){
  const f = plTel('locaux.journal'); if (!f) return;
  try { f(niveau, String(texte).slice(0, 2000)).catch(() => {}); } catch {}
}

/* ---------- Construction : groupes, lignes, contrôles ---------- */
function plGroupe(titre, lignes, note){
  const g = pbEl('div', { class: 'optgroup pl-groupe' }, pbEl('h3', { text: titre }));
  if (note) g.append(pbEl('p', { class: 'pb-groupe-note', text: note }));
  for (const l of lignes) if (l) g.append(l);
  return g;
}
// Ligne de réglage. o.off : grisée (o.soon : prévue plus tard → marquée « Bientôt » pour la recherche).
function plLigne(titre, desc, ctls, o = {}){
  const d = pbEl('span', { text: desc, id: o.descId });
  const ligne = pbEl('div', { class: 'setrow', id: o.id, 'data-bientot': o.soon ? '1' : null }, pbEl('div', { class: 'lab' }, pbEl('b', { text: titre }), d));
  const ctl = pbEl('div', { class: 'ctl' });
  for (const c of [].concat(ctls || [])) if (c) ctl.append(c);
  ligne.append(ctl);
  if (o.off) ligne.querySelectorAll('input,select,button').forEach(x => { x.disabled = true; });
  return ligne;
}
function plSwitch(libelle, valeur, onchange, o = {}){
  const i = pbEl('input', { type: 'checkbox', role: 'switch', 'aria-label': libelle, id: o.id, checked: !!valeur, disabled: !!o.off });
  if (onchange) i.addEventListener('change', () => onchange(i.checked, i));
  return pbEl('label', { class: 'switch', style: 'width:46px;height:26px' }, i, pbEl('span'));
}
// options : [[valeur, texte, grisée?], …]
function plListe(libelle, options, valeur, onchange, o = {}){
  const s = pbEl('select', { 'aria-label': libelle, id: o.id, disabled: !!o.off });
  for (const [v, t, off] of options) s.append(pbEl('option', { value: String(v), text: t, disabled: !!off, selected: String(v) === String(valeur) }));
  if (onchange) s.addEventListener('change', () => onchange(s.value, s));
  return s;
}
function plSegments(libelle, options, valeur, onchange, o = {}){
  const g = pbEl('div', { class: 'seg', role: 'group', 'aria-label': libelle, id: o.id });
  const boutons = options.map(([v, t]) => pbEl('button', { type: 'button', class: String(v) === String(valeur) ? 'on' : null, 'aria-pressed': String(v) === String(valeur) ? 'true' : 'false', disabled: !!o.off, 'data-v': String(v), text: t }));
  boutons.forEach(b => b.addEventListener('click', () => {
    boutons.forEach(x => { x.classList.toggle('on', x === b); x.setAttribute('aria-pressed', x === b ? 'true' : 'false'); });
    if (onchange) onchange(b.dataset.v);
  }));
  g.append(...boutons);
  return g;
}
function plCurseur(libelle, min, max, valeur, unite, onchange, o = {}){
  const val = pbEl('span', { class: 'muted pb-valeur', text: valeur + unite });
  const i = pbEl('input', { type: 'range', min, max, value: valeur, 'aria-label': libelle, disabled: !!o.off, step: o.pas || 1 });
  i.addEventListener('input', () => { val.textContent = i.value + unite; });
  if (onchange) i.addEventListener('change', () => onchange(Number(i.value)));
  return pbEl('span', { class: 'pb-curseur' }, i, val);
}
function plBouton(texte, onclick, o = {}){
  const b = pbEl('button', { type: 'button', class: 'btn' + (o.danger ? ' pb-danger' : ''), id: o.id, disabled: !!o.off, text: texte });
  if (onclick) b.addEventListener('click', async () => { if (b.dataset.occupe) return; b.dataset.occupe = '1'; try { await onclick(b); } finally { delete b.dataset.occupe; } });
  return b;
}
function plInfo(texte, id){ return pbEl('span', { class: 'muted pb-info', id, text: texte }); }   // les messages sont annoncés par plDire
function plDire(el, texte){ if (!el) return; el.textContent = texte; if (texte) announce(texte); }

/* ---------- Pages : sortir de « Bientôt disponible » ---------- */
// La page devient une page normale (plus « en préparation ») ; renvoie son élément.
function plActiverPage(id){
  const page = document.getElementById('oc-' + id); if (!page) return null;
  page.classList.remove('is-soon');
  const note = page.querySelector(':scope > .pb-note'); if (note) note.remove();
  const b = document.querySelector(`#optNav [data-oc="${id}"]`);
  if (b) { b.classList.remove('is-soon'); const s = b.querySelector('.soon'); if (s) s.remove(); }
  return page;
}
// Groupe existant (fabriqué par bientot.js) d'après son titre.
function plGroupeExistant(page, titre){
  return [...page.querySelectorAll(':scope > .optgroup')].find(g => { const h = g.querySelector('h3'); return h && h.firstChild && h.firstChild.textContent.trim() === titre; }) || null;
}
// Remplace les groupes de la page, dans l'ordre : un élément = nouveau groupe, un texte = groupe « Bientôt » gardé.
function plGroupes(page, liste){
  const anciens = [...page.querySelectorAll(':scope > .optgroup')];
  const gardes = liste.filter(x => typeof x === 'string').map(t => plGroupeExistant(page, t)).filter(Boolean);
  anciens.forEach(g => { if (!gardes.includes(g)) g.remove(); });
  for (const x of liste) { const g = typeof x === 'string' ? plGroupeExistant(page, x) : x; if (g) page.append(g); }
}

/* ---------- Relevé du jeu partagé (une seconde), sans toucher au poll de demarrage.js ---------- */
let plReleve = null;
async function plTick(){
  if (typeof window === 'undefined' || !window.tel || typeof window.tel.snapshot !== 'function') return;
  try { plReleve = await window.tel.snapshot(); } catch { return; }
  for (const f of PL_TICKS) { try { f(plReleve); } catch (e) { tchJournal('erreur', 'Paramètres locaux : ' + (e && e.message)); } }
}
// Le véhicule roule-t-il (vitesse non nulle dans le dernier relevé, jeu connecté) ?
const plRoule = (sn) => !!(sn && sn.connected && sn.live && Math.abs(Number(sn.live.speed) || 0) > 0.5);

/* ---------- Branchement ---------- */
if (typeof construirePagesBientot === 'function') {
  const plConstruireBase = construirePagesBientot;
  // eslint-disable-next-line no-global-assign
  construirePagesBientot = function () {
    plConstruireBase();
    for (const [id, f] of Object.entries(PL_PAGES)) { try { f(); } catch (e) { console.error('Paramètres locaux (' + id + ')', e); } }
    setTimeout(plDemarrer, 0);
  };
}
async function plDemarrer(){
  await plPrefsCharger();
  if (typeof openOptCat === 'function') {
    const base = openOptCat;
    // eslint-disable-next-line no-global-assign
    openOptCat = function (cat) { const r = base.apply(this, arguments); if (PL_OUVERTURES[cat]) try { PL_OUVERTURES[cat](); } catch {} return r; };
  }
  for (const f of PL_DEMARRAGES) { try { await f(); } catch (e) { console.error('Paramètres locaux', e); } }
  if (plTel('locaux.journal')) {
    window.addEventListener('error', e => tchJournal('erreur', `${e.message} (${(e.filename || '').split('/').pop()}:${e.lineno})`));
    window.addEventListener('unhandledrejection', e => tchJournal('erreur', 'Promesse rejetée : ' + ((e.reason && e.reason.message) || e.reason)));
  }
  if (window.tel && typeof window.tel.snapshot === 'function') { setInterval(plTick, 1000); plTick(); }
}

/* Paramètres → Langue & région (fonctionnel). L'appli n'existe qu'en français ; les formats (date, nombres,
   heure, premier jour de la semaine du Calendrier) s'appliquent partout d'un coup : les méthodes toLocale*
   des nombres et des dates sont enveloppées quand l'appli demande le français ('fr-FR', 'fr' ou rien).
   Les textes (mois, jours) restent en français ; seuls l'ordre et les séparateurs changent. */

const LR_FORMATS = {
  date: [['jma', '27/11/2026'], ['texte', '27 nov. 2026'], ['iso', '2026-11-27'], ['us', '11/27/2026']],
  nombres: [['fr', '1 234,5'], ['en', '1,234.5'], ['de', '1.234,5']],
};
const lrFr = loc => loc === undefined || loc === null || (typeof loc === 'string' && /^fr(-FR)?$/i.test(loc)) || (Array.isArray(loc) && loc.length > 0 && /^fr(-FR)?$/i.test(loc[0]));
function lrNombreLocale(loc, r){ return lrFr(loc) && r.nombres !== 'fr' ? ({ en: 'en-US', de: 'de-DE' })[r.nombres] || loc : loc; }
const LR_PARTS_DATE = ['weekday', 'era', 'year', 'month', 'day'], LR_PARTS_HEURE = ['hour', 'minute', 'second', 'dayPeriod', 'fractionalSecondDigits'];
/* Options d'une date : [{ loc, opts } de la partie date, { loc, opts } de la partie heure] (une partie peut manquer).
   kind : 'date' (toLocaleDateString), 'heure' (toLocaleTimeString), 'tout' (toLocaleString). */
function lrDateParts(kind, opts, r){
  const o = Object.assign({}, opts || {});
  const st = { short: { day: '2-digit', month: '2-digit', year: 'numeric' }, medium: { day: 'numeric', month: 'short', year: 'numeric' },
    long: { day: 'numeric', month: 'long', year: 'numeric' }, full: { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' } };
  if (o.dateStyle) { Object.assign(o, st[o.dateStyle] || st.short); delete o.dateStyle; }
  if (o.timeStyle) { Object.assign(o, { hour: '2-digit', minute: '2-digit' }, o.timeStyle === 'short' ? {} : { second: '2-digit' }); delete o.timeStyle; }
  const aDate = LR_PARTS_DATE.some(k => o[k]), aHeure = LR_PARTS_HEURE.some(k => o[k]);
  if (!aDate && !aHeure) {
    if (kind !== 'heure') Object.assign(o, { day: '2-digit', month: '2-digit', year: 'numeric' });
    if (kind !== 'date') Object.assign(o, { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  }
  const d = {}, h = {};
  for (const [k, v] of Object.entries(o)) (LR_PARTS_HEURE.includes(k) || k === 'hour12' || k === 'hourCycle' ? h : d)[k] = v;
  const partDate = LR_PARTS_DATE.some(k => d[k]) ? { loc: 'fr-FR', opts: d } : null;
  if (partDate && !d.weekday && !['long', 'short', 'narrow'].includes(d.month)) {   // date en chiffres : le format choisi
    if (r.date === 'iso') { partDate.loc = 'sv-SE'; if (d.day) d.day = '2-digit'; if (d.month) d.month = '2-digit'; }
    else if (r.date === 'us') partDate.loc = 'en-US';
    else if (r.date === 'texte' && d.month) { d.month = 'short'; if (d.day) d.day = 'numeric'; }
  }
  let partHeure = null;
  if (LR_PARTS_HEURE.some(k => h[k])) {
    if (r.heure === '12') { h.hour12 = true; delete h.hourCycle; }
    partHeure = { loc: r.heure === '12' ? 'en-US' : 'fr-FR', opts: Object.assign({ timeZone: o.timeZone }, h) };
    if (!partHeure.opts.timeZone) delete partHeure.opts.timeZone;
  }
  if (partDate && o.timeZone) partDate.opts.timeZone = o.timeZone;
  return [partDate, partHeure];
}
const lrDefaut = r => r.date === 'jma' && r.nombres === 'fr' && r.heure === '24';
function lrReglages(){ return { date: plGet('lr.date'), nombres: plGet('lr.nombres'), heure: plGet('lr.heure') }; }

// Enveloppes installées une seule fois, au chargement (avant tout affichage).
function lrInstaller(){
  if (typeof Number === 'undefined' || Number.prototype.toLocaleString.__tch) return false;
  const N = Number.prototype.toLocaleString, D = Date.prototype.toLocaleDateString, T = Date.prototype.toLocaleTimeString, S = Date.prototype.toLocaleString;
  const nombre = function (loc, opts) { const r = lrReglages(); return N.call(this, lrNombreLocale(loc, r), opts); };
  const date = (orig, kind) => function (loc, opts) {
    const r = lrReglages();
    if (!lrFr(loc) || lrDefaut(r) || isNaN(this.getTime())) return orig.call(this, loc, opts);
    try {
      const [pd, ph] = lrDateParts(kind, opts, r);
      return [pd && D.call(this, pd.loc, pd.opts), ph && T.call(this, ph.loc, ph.opts)].filter(Boolean).join(' ');
    } catch { return orig.call(this, loc, opts); }
  };
  try {
    const def = (proto, nom, f) => { f.__tch = true; Object.defineProperty(proto, nom, { value: f, writable: true, configurable: true }); };
    def(Number.prototype, 'toLocaleString', nombre);
    def(Date.prototype, 'toLocaleDateString', date(D, 'date'));
    def(Date.prototype, 'toLocaleTimeString', date(T, 'heure'));
    def(Date.prototype, 'toLocaleString', date(S, 'tout'));
    return true;
  } catch { return false; }
}
const LR_ACTIF = typeof document !== 'undefined' ? lrInstaller() : false;

/* ---------- Calendrier : premier jour de la semaine ---------- */
// Grille du Calendrier commençant le lundi → commençant le dimanche (en-têtes et cases vides du début).
function lrDimanche(box){
  const g = box && box.querySelector('.fr-grille'); if (!g) return;
  const tetes = g.querySelectorAll('.fr-jsem'); if (tetes.length !== 7) return;
  g.insertBefore(tetes[6], tetes[0]);
  const vides = g.querySelectorAll('.fr-case.vide'), n = vides.length;
  if (n === 6) vides.forEach(v => v.remove());
  else { const v = document.createElement('div'); v.className = 'fr-case vide'; v.setAttribute('aria-hidden', 'true'); g.insertBefore(v, g.querySelector('.fr-case')); }
}
PL_DEMARRAGES.push(() => {
  if (typeof frRenderCalendrier !== 'function') return;
  const base = frRenderCalendrier;
  // eslint-disable-next-line no-global-assign
  frRenderCalendrier = function () { const r = base.apply(this, arguments); if (plGet('lr.semaine') === 'dimanche') lrDimanche(document.getElementById('frCal')); return r; };
});

/* ---------- Page ---------- */
PL_PAGES.langue = () => {
  const page = plActiverPage('langue'); if (!page) return;
  const msg = plInfo('', 'lrMsg');
  const exemple = () => { const d = new Date(2026, 10, 27, 15, 5); return `Exemple : ${d.toLocaleDateString('fr-FR')} · ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })} · ${(1234.5).toLocaleString('fr-FR')}`; };
  const changer = (k) => (v) => { plSet(k, v); plDire(msg, exemple() + '. Les pages déjà ouvertes suivent à leur prochaine mise à jour.'); };
  const off = !LR_ACTIF;
  const pasFaite = ['English', 'Deutsch', 'Español', 'Italiano', 'Polski', 'Português'].map(l => [l, l + ' (traduction pas encore faite)', true]);
  plGroupes(page, [
    plGroupe('Langue', [
      plLigne('Langue de l’appli', 'Pour l’instant, l’appli n’existe qu’en français. Les autres langues viendront avec leur traduction.',
        plListe('Langue de l’appli', [['fr', 'Français'], ...pasFaite], 'fr')),
      plLigne('Noms des villes et des marchandises', 'Ils viennent du jeu, tels quels : sans traduction de l’appli, il n’y a rien d’autre à choisir pour l’instant.',
        plSegments('Noms des villes et des marchandises', [['jeu', 'Comme le jeu'], ['appli', 'Langue de l’appli']], 'jeu', null, { off: true }), { off: true, soon: true }),
    ]),
    plGroupe('Formats', [
      plLigne('Format de la date', 'Dans la Feuille de route, le Calendrier et les notes.', plListe('Format de la date', LR_FORMATS.date, plGet('lr.date'), changer('lr.date'), { off })),
      plLigne('Format des nombres', 'Séparateur des milliers et des décimales.', plListe('Format des nombres', LR_FORMATS.nombres, plGet('lr.nombres'), changer('lr.nombres'), { off })),
      plLigne('Heure', 'Sur 24 heures ou 12 heures.', plSegments('Heure', [['24', '24 h'], ['12', '12 h']], plGet('lr.heure'), changer('lr.heure'), { off })),
      plLigne('Premier jour de la semaine', 'Pour le Calendrier de la Feuille de route.', [msg,
        plListe('Premier jour de la semaine', [['lundi', 'Lundi'], ['dimanche', 'Dimanche']], plGet('lr.semaine'), v => {
          plSet('lr.semaine', v); plDire(msg, 'Le Calendrier commence maintenant le ' + v + '.');
          if (typeof frRenderCalendrier === 'function' && typeof frJournalCache !== 'undefined' && frJournalCache) try { frRenderCalendrier(); } catch {}
        })]),
    ]),
    plGroupe('Argent', [
      plLigne('Monnaie affichée', 'Le jeu donne les montants en € (ETS2) et en $ (ATS), sans taux de change : changer seulement le symbole afficherait de faux montants. L’appli garde donc la monnaie du jeu.',
        plListe('Monnaie affichée', [['jeu', 'Celle du jeu']], 'jeu', null, { off: true }), { off: true }),
    ]),
  ]);
};

/* Rentabilité des missions et débrief de fin de mission (Diamond 1.0, F5 et F6).
   Seulement ce que le jeu envoie : revenu, péages, ferries, trains, amendes, pénalités, litres consommés,
   distance, dépassements de vitesse, dégâts de la cargaison. Le jeu ne donne ni le prix du carburant ni le coût
   des réparations, ni le pays d'une amende : l'appli note la position et en déduit la ville la plus proche.
   Euros (ETS2) et dollars (ATS) ne sont jamais additionnés. Fonctions pures testées dans tools/verify.test.js. */

const rentaFini = v => (typeof v === 'number' && Number.isFinite(v)) ? v : null;

/** Ville la plus proche d'une position du jeu (données app/data/villes.js), ou null. */
function villeProche(jeu, x, z, villes = (typeof window !== 'undefined' && window.TCH_VILLES) || null){
  if (rentaFini(x) == null || rentaFini(z) == null || !villes) return null;
  let best = null, d2 = Infinity;
  for (const v of villes[jeu === 'ats' ? 'ats' : 'ets2'] || []) {
    const d = (v[2] - x) ** 2 + (v[3] - z) ** 2;
    if (d < d2) { d2 = d; best = v[1]; }
  }
  return best;
}

/** Bilan d'une mission : bénéfice, frais et revenu au km, consommation, amendes (type, lieu). */
function rentaMission(j, villes){
  const jeu = j && j.game === 'ats' ? 'ats' : 'ets2';
  const kmRoules = rentaFini(j.distance) != null && j.distance > 0 ? j.distance : null;
  const items = Array.isArray(j.expenseItems) ? j.expenseItems.filter(i => rentaFini(i.amount) != null) : [];
  const depenses = rentaFini(j.expenses) != null ? j.expenses : (items.length ? items.reduce((a, i) => a + i.amount, 0) : null);
  const revenu = rentaFini(j.revenue);
  const amendes = items.filter(i => i.type === 'amende').map(i => ({
    type: (typeof DEP_INFRACTIONS !== 'undefined' && DEP_INFRACTIONS[i.offence]) || i.offence || 'Infraction',
    lieu: villeProche(jeu, i.x, i.z, villes), montant: i.amount }));
  const litres = rentaFini(j.fuelUsed) != null && j.fuelUsed > 0 ? j.fuelUsed : null;
  return {
    jeu, km: kmRoules, revenu, depenses,
    benefice: revenu != null && depenses != null ? revenu - depenses : (revenu != null && !items.length ? revenu : null),
    fraisKm: depenses != null && kmRoules ? depenses / kmRoules : null,
    revenuKm: revenu != null && kmRoules ? revenu / kmRoules : null,
    litres100: litres && kmRoules ? litres / kmRoules * 100 : null,
    amendes
  };
}

/** Résumé de plusieurs missions, par jeu (donc par monnaie). Missions annulées : comptées dans les frais. */
function rentaResume(jobs, villes){
  const out = {};
  for (const j of jobs || []) {
    const r = rentaMission(j, villes), t = (out[r.jeu] ||= { missions: 0, benefice: 0, km: 0, revenu: 0, depenses: 0, litres: 0, kmLitres: 0, amendesParType: {}, amendesParLieu: {} });
    t.missions++;
    if (r.benefice != null) t.benefice += r.benefice;
    if (r.revenu != null) t.revenu += r.revenu;
    if (r.depenses != null) t.depenses += r.depenses;
    if (r.km) t.km += r.km;
    if (r.litres100 != null) { t.litres += r.litres100 * r.km / 100; t.kmLitres += r.km; }
    for (const a of r.amendes) {
      const ty = (t.amendesParType[a.type] ||= { n: 0, montant: 0 }); ty.n++; ty.montant += a.montant;
      const li = (t.amendesParLieu[a.lieu || 'Lieu inconnu'] ||= { n: 0, montant: 0 }); li.n++; li.montant += a.montant;
    }
  }
  for (const t of Object.values(out)) {
    t.beneficeMoyen = t.missions ? t.benefice / t.missions : null;
    t.fraisKm = t.km ? t.depenses / t.km : null;
    t.revenuKm = t.km ? t.revenu / t.km : null;
    t.litres100 = t.kmLitres ? t.litres / t.kmLitres * 100 : null;
  }
  return out;
}

/** Débrief : note de conduite sur 100 (A à E), raisons, bénéfice et trajet. null pour une mission non livrée. */
function debriefMission(j, villes){
  if (!j || j.status !== 'livrée') return null;
  const r = rentaMission(j, villes);
  let points = 100; const raisons = [];
  const exces = rentaFini(j.overPct) || 0;
  if (exces > 0.5) { const p = Math.min(40, Math.round(exces * 2)); points -= p; raisons.push(`Excès de vitesse sur ${Math.round(exces)} % du trajet (−${p})`); }
  const degats = rentaFini(j.damage) || 0;
  if (degats > 0.005) { const p = Math.min(30, Math.round(degats * 100)); points -= p; raisons.push(`Cargaison abîmée à ${Math.round(degats * 100)} % (−${p})`); }
  if (r.amendes.length) { const p = Math.min(30, r.amendes.length * 10); points -= p; raisons.push(`${r.amendes.length} amende${r.amendes.length > 1 ? 's' : ''} (−${p})`); }
  points = Math.max(0, points);
  const note = points >= 90 ? 'A' : points >= 75 ? 'B' : points >= 60 ? 'C' : points >= 40 ? 'D' : 'E';
  if (!raisons.length) raisons.push('Conduite propre : aucun excès, aucune amende, cargaison intacte.');
  const duree = rentaFini(j.started) != null && rentaFini(j.ended) != null && j.ended > j.started ? Math.round((j.ended - j.started) / 60000) : null;
  return { note, points, raisons, benefice: r.benefice, jeu: r.jeu, trajet: { de: j.from || '—', a: j.to || '—', km: r.km, minutes: duree } };
}

/* ---------- Affichage ---------- */
const rentaArgent = (n, jeu) => n == null ? '—' : fmt(Math.round(n)) + ' ' + (jeu === 'ats' ? '$' : '€');
const rentaAuKm = (n, jeu) => n == null ? '—' : n.toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' ' + (jeu === 'ats' ? '$' : '€') + '/km';
const rentaConso = n => n == null ? '—' : n.toLocaleString('fr-FR', { maximumFractionDigits: 1 }) + ' L/100 km';

/** Bloc « Rentabilité » (en tête de l'onglet Dépenses) pour une mission ou toutes. */
function rentaHtml(jobs, mission){
  const res = rentaResume(mission ? [mission] : jobs);
  const jeux = Object.keys(res);
  if (!jeux.length) return '';
  return jeux.map(g => {
    const t = res[g], suffixe = jeux.length > 1 ? (g === 'ats' ? ' (ATS)' : ' (ETS2)') : '';
    const types = Object.entries(t.amendesParType).sort((a, b) => b[1].montant - a[1].montant);
    const lieux = Object.entries(t.amendesParLieu).sort((a, b) => b[1].montant - a[1].montant);
    const liste = (l, titre) => l.length ? `<div><h4 class="t-sous">${titre}</h4><ul class="renta-liste">${l.map(([k, v]) => `<li><span>${escM(k)} <span class="muted">× ${v.n}</span></span><b class="t-num">${rentaArgent(v.montant, g)}</b></li>`).join('')}</ul></div>` : '';
    return `<section class="panel renta" aria-label="Rentabilité${suffixe}"><h3 class="t-sous">Rentabilité${suffixe}</h3>
      <div class="kpis">${kpi(mission ? 'Bénéfice de la mission' : 'Bénéfice moyen par mission', rentaArgent(mission ? t.benefice : t.beneficeMoyen, g))}${kpi('Revenu au km', rentaAuKm(t.revenuKm, g))}${kpi('Frais au km', rentaAuKm(t.fraisKm, g))}${kpi('Consommation', rentaConso(t.litres100))}</div>
      ${types.length ? `<div class="renta-amendes">${liste(types, 'Amendes par type')}${liste(lieux, 'Amendes par lieu (ville la plus proche)')}</div>` : '<p class="muted">Aucune amende sur ce choix.</p>'}
      ${typeof modesRentaHtml === 'function' ? modesRentaHtml(mission ? [mission] : jobs, g) : ''}
      <p class="muted">Frais = péages, ferries, trains, amendes et pénalités reçus du jeu. Le carburant et les réparations ne sont pas comptés : le jeu ne donne pas leur prix.</p></section>`;
  }).join('');
}

/** Débrief court (Accueil, détail d'un trajet). */
function debriefHtml(j){
  const d = debriefMission(j); if (!d) return '';
  const t = d.trajet, duree = t.minutes != null ? ` · ${Math.floor(t.minutes / 60)} h ${String(t.minutes % 60).padStart(2, '0')}` : '';
  return `<div class="debrief" role="group" aria-label="Débrief de la mission">
    <div class="debrief-note note-${d.note}" aria-label="Note de conduite ${d.note}, ${d.points} sur 100"><b>${d.note}</b><span>${d.points}/100</span></div>
    <div class="debrief-corps"><b>${escM(t.de)} → ${escM(t.a)}</b><span class="muted">${t.km != null ? km(t.km) : '—'}${duree} · bénéfice ${rentaArgent(d.benefice, d.jeu)}</span>
      <ul>${d.raisons.map(r => `<li>${escM(r)}</li>`).join('')}</ul>${typeof modesDebriefHtml === 'function' ? modesDebriefHtml(j) : ''}</div></div>`;
}

/* Fin de mission pendant que l'appli est ouverte : annonce du débrief (lecteurs d'écran) */
let rentaDerniereFin = null;
function debriefTick(sn){
  const j = sn && Array.isArray(sn.jobs) ? sn.jobs[0] : null; if (!j) return;
  if (rentaDerniereFin === null) { rentaDerniereFin = j.ended; return; }   // au démarrage : pas d'annonce
  if (j.ended === rentaDerniereFin) return;
  rentaDerniereFin = j.ended;
  const d = debriefMission(j);
  if (d) announce(`Mission terminée : note ${d.note}, bénéfice ${rentaArgent(d.benefice, d.jeu)}.`);
}

/* Économie réaliste et carrière / comptabilité. Les montants calculés ici sont des ESTIMATIONS de l'appli :
   le jeu ne donne ni le prix du carburant, ni un salaire, ni une assurance. Ils sont toujours affichés avec
   la mention « estimé » et jamais additionnés aux montants réels du jeu sans le dire.
   Euros (ETS2) et dollars (ATS) jamais mélangés. Fonctions pures testées dans tests/modes.test.js. */

// Valeurs par défaut (réglables par jeu dans la carte Mode réaliste) :
// - gazole : 1,65 €/L (moyenne européenne 2025-2026) ; 1,05 $/L ≈ 4,00 $ le gallon (États-Unis) ;
// - salaire du chauffeur : 18 €/h ; 30 $/h, par heure de jeu en service (moteur allumé ou camion qui roule) ;
// - assurance et usure du camion : 0,12 €/km ; 0,20 $/km (≈ 0,32 $ le mile).
const ECONOMIE = {
  ets2: { prixLitre: 1.65, salaireHeure: 18, coutKm: 0.12, monnaie: '€' },
  ats: { prixLitre: 1.05, salaireHeure: 30, coutKm: 0.20, monnaie: '$' }
};
/** Réglages d'économie d'un jeu : ceux du joueur, sinon les valeurs par défaut. */
function economieReglages(m, jeu){
  const d = ECONOMIE[jeu === 'ats' ? 'ats' : 'ets2'], v = (k) => Number.isFinite(Number(m && m[k])) && Number(m[k]) >= 0 && m[k] !== '' && m[k] != null ? Number(m[k]) : d[k];
  return { prixLitre: v('prixLitre'), salaireHeure: v('salaireHeure'), coutKm: v('coutKm'), monnaie: d.monnaie };
}
const coutsVides = () => ({ carburant: 0, salaire: 0, assurance: 0 });
const coutsTotal = c => c ? (c.carburant || 0) + (c.salaire || 0) + (c.assurance || 0) : 0;
function coutsAjouter(a, b){ a = Object.assign(coutsVides(), a || {}); for (const k of ['carburant', 'salaire', 'assurance']) a[k] += (b && b[k]) || 0; return a; }
/** Coûts estimés depuis le relevé précédent. s = { t, odo } (suivi), litres = carburant ajouté depuis le relevé précédent. */
function coutsAvancer(s, L, litres, r){
  s = Object.assign({ t: null, odo: null }, s || {});
  const d = coutsVides();
  if (!L || L.paused) return { s, d };
  d.carburant = (litres > 0 ? litres : 0) * r.prixLitre;
  const t = Number(L.gameTime), odo = Number(L.odometer);
  const enService = Number(L.rpm) > 100 || Math.abs(Number(L.speed) || 0) * 3.6 > 2;
  if (Number.isFinite(t)) { const dt = s.t == null ? 0 : t - s.t; if (enService && dt > 0 && dt <= 30) d.salaire = dt / 60 * r.salaireHeure; s.t = t; }
  if (Number.isFinite(odo)) { const km = s.odo == null ? 0 : odo - s.odo; if (km > 0 && km < 50) d.assurance = km * r.coutKm; s.odo = odo; }
  return { s, d };
}

/* ---------- Carrière / comptabilité ---------- */
// Charges fixes mensuelles saisies par le joueur (crédit du camion, garages, salaires).
const CHARGES = [['credit', 'Crédit du camion'], ['garages', 'Garages'], ['salaires', 'Salaires']];
const chargesTotal = ch => CHARGES.reduce((a, [k]) => a + (Number(ch && ch[k]) > 0 ? Number(ch[k]) : 0), 0);
const moisCle = (d = new Date()) => d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0');
function moisBornes(d = new Date()){ return [new Date(d.getFullYear(), d.getMonth(), 1).getTime(), new Date(d.getFullYear(), d.getMonth() + 1, 1).getTime()]; }
/** Bilan du mois : revenus et dépenses RÉELS (missions du jeu), charges fixes, coûts ESTIMÉS, solde. */
function bilanMois(jobs, jeu, debut, fin, charges, estimes){
  jeu = jeu === 'ats' ? 'ats' : 'ets2';
  const sel = (jobs || []).filter(j => j && (j.game === 'ats' ? 'ats' : 'ets2') === jeu && Number.isFinite(j.ended) && j.ended >= debut && j.ended < fin);
  const somme = k => sel.reduce((a, j) => a + (Number.isFinite(j[k]) ? j[k] : 0), 0);
  const revenus = somme('revenue'), depenses = somme('expenses'), ch = chargesTotal(charges), est = coutsTotal(estimes);
  return { jeu, missions: sel.length, revenus, depenses, soldeReel: revenus - depenses, charges: ch, estimes: est, solde: revenus - depenses - ch - est };
}

/* ---------- Affichage commun (carte Carrière, Entreprise → Finances, rentabilité, débrief) ---------- */
const modesArgent = (n, jeu) => n == null ? '—' : Math.round(n).toLocaleString('fr-FR') + ' ' + (jeu === 'ats' ? '$' : '€');
const ESTIME = '<span class="mode-estime">estimé</span>';
function comptaBilanHtml(b){
  const ligne = (l, v, est) => `<li><span>${l}${est ? ' ' + ESTIME : ''}</span><b class="t-num">${v}</b></li>`;
  return `<ul class="mode-compta">
    ${ligne(`Revenus réels <span class="muted">(${b.missions} mission${b.missions > 1 ? 's' : ''})</span>`, modesArgent(b.revenus, b.jeu))}
    ${ligne('Dépenses réelles <span class="muted">(péages, amendes…)</span>', '− ' + modesArgent(b.depenses, b.jeu))}
    ${ligne('Charges fixes du mois', '− ' + modesArgent(b.charges, b.jeu))}
    ${ligne('Coûts du Mode réaliste', '− ' + modesArgent(b.estimes, b.jeu), true)}
    <li class="mode-compta-total"><span>Solde du mois ${ESTIME}</span><b class="t-num">${b.solde < 0 ? '<span class="sr-only">négatif : </span>' : ''}${modesArgent(b.solde, b.jeu)}</b></li></ul>
    <p class="muted">Solde réel du jeu (revenus − dépenses) : ${modesArgent(b.soldeReel, b.jeu)}. Le solde du mois retire en plus les charges fixes et les coûts estimés.</p>`;
}
/** Bloc « Comptabilité du mois » (carte Carrière et Entreprise → Finances), ou '' si la carte est désactivée. */
function comptaHtml(jeu, titre){
  if (typeof modesDe !== 'function') return '';
  jeu = jeuModes(jeu); const m = modesDe(jeu);
  if (!m.carriere) return '';
  const [d, f] = moisBornes();
  const b = bilanMois(modesJobs(), jeu, d, f, m.charges, store.get('modes.couts.' + jeu + '.' + moisCle(), null));
  const mois = new Date().toLocaleDateString('fr-FR', { month: 'long', year: 'numeric' });
  return `<section class="panel mode-compta-bloc" aria-labelledby="comptaTitre${titre ? 'Ent' : ''}"><h2 class="t-sous" id="comptaTitre${titre ? 'Ent' : ''}">Comptabilité de ${mois}${titre ? ' <span class="muted">(Modes de jeu)</span>' : ''}</h2>${comptaBilanHtml(b)}</section>`;
}
/** Coûts estimés d'une mission terminée (Mode réaliste, économie), ou null. */
function coutsMission(j){
  const r = typeof modesMission === 'function' ? modesMission(j) : null;
  return r && r.couts && coutsTotal(r.couts) > 0 ? r.couts : null;
}
/** Ligne « coûts estimés » ajoutée au bloc Rentabilité (Feuille de route → Dépenses). */
function modesRentaHtml(jobs, jeu){
  const liste = (jobs || []).filter(j => (j.game === 'ats' ? 'ats' : 'ets2') === jeu);
  let c = coutsVides(), n = 0, benef = 0;
  for (const j of liste) { const cm = coutsMission(j); if (!cm) continue; n++; c = coutsAjouter(c, cm); benef += (Number(j.revenue) || 0) - (Number(j.expenses) || 0) - coutsTotal(cm); }
  if (!n) return '';
  return `<div class="mode-renta"><h4 class="t-sous">Coûts du Mode réaliste ${ESTIME}</h4>
    <p>Sur ${n} mission${n > 1 ? 's' : ''} : carburant ${modesArgent(c.carburant, jeu)}, salaire ${modesArgent(c.salaire, jeu)}, assurance et usure ${modesArgent(c.assurance, jeu)}.
    Bénéfice après ces coûts : <b>${modesArgent(benef / n, jeu)}</b> par mission ${ESTIME}.</p>
    <p class="muted">Ces coûts sont calculés par l’appli (Modes de jeu), pas par le jeu : ils ne sont pas dans les frais ci-dessus.</p></div>`;
}

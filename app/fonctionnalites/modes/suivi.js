/* Suivi en direct des Modes de jeu (blocs redessinés seuls, à chaque relevé, seulement s'ils changent)
   et ajouts au débrief de fin de mission. Les valeurs calculées par l'appli sont marquées « estimé ». */

function majBloc(id, html, force){
  const box = document.getElementById(id); if (!box) return;
  if (!force && box.dataset.html === html) return;   // rien de neuf : on ne touche pas au focus
  box.dataset.html = html; box.innerHTML = html;
}
const suiviTitre = (id, t) => `<h3 class="t-sous" id="${id}">${t}</h3>`;
const pctTxt = v => Math.round(v) + ' %';
function renderModesSuivi(force){
  if (!document.getElementById('suivi-realiste')) return;
  const g = jeuModes(), m = modesDe(g), s = store.get('modes.suivi.' + g, {}) || {}, L = modesDernierSn && modesDernierSn.connected ? modesDernierSn.live : null;
  majBloc('suivi-realiste', m.realiste ? suiviRealiste(g, m, s, L) : '<p class="muted">Active le Mode réaliste pour suivre ces règles pendant que tu roules.</p>', force);
  majBloc('suivi-eco', m.eco ? suiviEco(s.eco) : '<p class="muted">Désactivée : aucun calcul.</p>', force);
  majBloc('suivi-confort', m.confort ? suiviConfort(s.confort, L) : '<p class="muted">Désactivé : aucun calcul.</p>', force);
  majBloc('suivi-carriere', m.carriere ? comptaHtml(g) : '<p class="muted">Active la carte pour saisir tes charges et voir le bilan du mois.</p>', force);
  const st = id => { const el = document.getElementById(id); return el; };
  if (st('modeEtat-annonces')) { const on = annoncesActives(), sw = st('modeSw-annonces'); if (sw && sw.checked !== on) { sw.checked = on; st('modeEtat-annonces').textContent = etatTexte(on); st('modeEtat-annonces').classList.toggle('on', on); st('modeCarte-annonces').classList.toggle('on', on); } }
}
function suiviRealiste(g, m, s, L){
  const parts = [];
  if (m.chrono) {
    const c = Object.assign(chronoNeuf(), store.get('chrono.' + g, null) || {}), lj = chronoLimiteJour(c);
    const derniere = c.infractions.length ? c.infractions[c.infractions.length - 1] : null;
    const ampMax = c.reduits < CHRONO.reduitsMax ? CHRONO.amplitudeReduite : CHRONO.amplitude;
    parts.push(`<section class="mode-suivi" aria-labelledby="chronoTitre">${suiviTitre('chronoTitre', 'Chronotachygraphe')}
      <div class="kpis">${kpi('Conduite continue', hm(c.continu) + ' / 4 h 30')}${kpi('Conduite du jour', hm(c.jour) + ' / ' + lj / 60 + ' h')}${kpi('Semaine', hm(c.semaine) + ' / 56 h')}${kpi('Deux semaines', hm(c.semaine + c.semainePrec) + ' / 90 h')}
        ${kpi('Pause en cours', hm(c.pause))}${kpi('Repos à commencer dans', c.repos ? 'repos en cours' : hm(ampMax - c.amplitude))}${kpi('Journées de 10 h', c.longs + ' / 2')}${kpi('Repos réduits', c.reduits + ' / 3')}${kpi('Infractions', String(c.infractions.length))}</div>
      ${derniere ? `<p class="muted">Dernière infraction : ${escM(CHRONO_TEXTES[derniere.type] || derniere.type)}.</p>` : ''}</section>`);
  }
  const lignes = [];
  if (m.permis) { const p = Object.assign(permisNeuf(), s.permis || {}); lignes.push(['Permis', p.suspendu ? '<b class="mode-alerte"><span aria-hidden="true">⚠</span> Permis suspendu (0 point)</b>' : `${p.points} / 12 points${p.points < 12 ? ` · prochain point dans ${Math.max(0, Math.round(1000 - p.kmSans))} km` : ''}`]); }
  if (m.vitesse) { const v = s.vitesse || {}, lim = L ? vitesseLimite(L, g) : null; lignes.push(['Vitesse', `${v.n || 0} excès (dont ${v.nGros || 0} gros)${lim ? ` · limite actuelle ${Math.round(lim.kmh)} km/h (${lim.cause})` : ''}${v.exces ? ' · <b class="mode-alerte">en excès</b>' : ''}`]); }
  if (m.surcharge) { const e = L ? surchargeEtat(L, g) : null; lignes.push(['Masse totale', e ? `${(e.total / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} t <span class="mode-estime">estimé</span> / ${(e.limite / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} t${e.special ? ' · convoi exceptionnel autorisé' : e.surcharge ? ' · <b class="mode-alerte">surcharge</b>' : ''}` : 'pas de remorque chargée']); }
  if (m.panne) { const c = s.carburant || {}; lignes.push(['Carburant', c.sec ? '<b class="mode-alerte">panne sèche</b>' : c.reserve ? '<b class="mode-alerte">réserve</b>' : 'normal']); }
  if (lignes.length) parts.push(`<section class="mode-suivi" aria-labelledby="reglesTitre">${suiviTitre('reglesTitre', 'Règles en cours')}<ul class="mode-bat">${lignes.map(([l, v]) => `<li><span>${l}</span><span>${v}</span></li>`).join('')}</ul></section>`);
  if (m.batterie || m.pneus || m.entretien) parts.push(suiviCamions(g, m));
  if (m.economie) {
    const c = store.get('modes.couts.' + g + '.' + moisCle(), null) || coutsVides();
    parts.push(`<section class="mode-suivi" aria-labelledby="coutsTitre">${suiviTitre('coutsTitre', 'Coûts du mois <span class="mode-estime">estimé</span>')}
      <div class="kpis">${kpi('Carburant', modesArgent(c.carburant, g))}${kpi('Salaire', modesArgent(c.salaire, g))}${kpi('Assurance et usure', modesArgent(c.assurance, g))}${kpi('Total', modesArgent(coutsTotal(c), g))}</div>
      <p class="muted">Calculés par l’appli, pas par le jeu. Ils s’ajoutent à la rentabilité et au débrief, toujours à part des montants réels.</p></section>`);
  }
  return parts.join('') || '<p class="muted">Aucune règle cochée.</p>';
}
function suiviCamions(g, m){
  const bat = store.get('batterie.' + g, {}) || {}, pn = store.get('pneus.' + g, {}) || {}, en = store.get('entretien.' + g, {}) || {};
  const r = { vidangeKm: Number(m.vidangeKm) || ENTRETIEN.vidangeKm, controleJours: Number(m.controleJours) || ENTRETIEN.controleJours };
  const camions = [...new Set([...(m.batterie ? Object.keys(bat) : []), ...(m.pneus ? Object.keys(pn) : []), ...(m.entretien ? Object.keys(en) : [])])];
  const ligne = k => {
    const x = [];
    if (m.batterie && bat[k]) x.push(`batterie ${pctTxt(bat[k].sante)}`);
    if (m.pneus && pn[k]) x.push(`pneus ${pctTxt(pn[k].sante)}`);
    if (m.entretien && en[k]) {
      const e = entretienReste(en[k], r);
      if (e.km != null) x.push(e.km < 0 ? '<b class="mode-alerte">vidange en retard</b>' : `vidange dans ${Math.round(e.km).toLocaleString('fr-FR')} km`);
      if (e.jours != null) x.push(e.jours < 0 ? '<b class="mode-alerte">contrôle en retard</b>' : `contrôle dans ${Math.ceil(e.jours)} j`);
    }
    return `<li><span>${escM(k)}</span><span>${x.join(' · ')}</span></li>`;
  };
  return `<section class="mode-suivi" aria-labelledby="camionsTitre">${suiviTitre('camionsTitre', 'Camions suivis')}<ul class="mode-bat">${camions.length ? camions.map(ligne).join('') : '<li class="muted">Aucun camion suivi pour l’instant : roule avec le Mode réaliste activé.</li>'}</ul></section>`;
}
function suiviEco(e){
  e = Object.assign(ecoNeuf(), e || {});
  const direct = e.n ? Math.round(e.direct) : null;
  return `<div class="kpis">${kpi('Score en direct', direct == null ? '—' : direct + ' / 100 (' + noteLettre(direct) + ')')}${kpi('Moyenne', e.n ? ecoScore(e) + ' / 100' : '—')}${kpi('Freinages brusques', String(e.freinages))}${kpi('Accélérations brusques', String(e.accelerations))}</div>
    <p class="mode-conseil">${e.n ? (e.conseil ? '<span aria-hidden="true">💡</span> ' + ECO_CONSEILS[e.conseil] : '<span aria-hidden="true">✓</span> Conduite souple : continue comme ça.') : 'Roule pour voir ton score.'}</p>`;
}
function suiviConfort(c, L){
  if (!c) return `<p class="muted">${L && L.busJob ? 'Service en cours : le suivi commence.' : 'Prends un service en car pour voir la note de confort.'}</p>`;
  const n = confortScore(c);
  return `<div class="kpis">${kpi('Confort du service', n + ' / 100 (' + noteLettre(n) + ')')}${kpi('Freinages brusques', String(c.freinages))}${kpi('Virages brusques', String(c.virages))}${kpi('Démarrages brusques', String(c.accelerations))}</div>`;
}

/* ---------- Débrief de fin de mission (ajouté par debriefHtml, rentabilite.js) ---------- */
function modesDebriefHtml(j){
  const r = modesMission(j); if (!r) return '';
  const jeu = j.game === 'ats' ? 'ats' : 'ets2', li = [];
  if (r.realiste) { const n = noteRealiste(r); li.push(`<b>Mode réaliste : ${n.note} (${n.points}/100)</b> · ${n.raisons.map(escM).join(' · ')}`); }
  if (r.suspendu) li.push('<b class="mode-alerte"><span aria-hidden="true">⚠</span> Permis suspendu pendant la mission.</b>');
  if (r.eco && r.eco.n) { const p = ecoScore(r.eco); li.push(`<b>Éco-conduite : ${noteLettre(p)} (${p}/100)</b> · ${r.eco.freinages} freinage${r.eco.freinages > 1 ? 's' : ''} brusque${r.eco.freinages > 1 ? 's' : ''}`); }
  if (r.car && r.confort) { const p = confortScore(r.confort); li.push(`<b>Confort des passagers : ${noteLettre(p)} (${p}/100)</b> · ${r.confort.freinages} freinage(s), ${r.confort.virages} virage(s), ${r.confort.accelerations} démarrage(s) brusques`); }
  if (r.couts && coutsTotal(r.couts) > 0) {
    const reel = Number.isFinite(j.revenue) ? j.revenue - (Number(j.expenses) || 0) : null;
    li.push(`Coûts du Mode réaliste <span class="mode-estime">estimé</span> : carburant ${modesArgent(r.couts.carburant, jeu)}, salaire ${modesArgent(r.couts.salaire, jeu)}, assurance et usure ${modesArgent(r.couts.assurance, jeu)}${reel != null ? ` · bénéfice après ces coûts ${modesArgent(reel - coutsTotal(r.couts), jeu)} <span class="mode-estime">estimé</span>` : ''}`);
  }
  return li.length ? `<ul class="mode-debrief" aria-label="Modes de jeu">${li.map(x => `<li>${x}</li>`).join('')}</ul>` : '';
}

// Launcher : versions installées, lancement, test de vitesse et historique (aucun script en ligne : CSP stricte).
'use strict';
const T = window.__TAURI__;
const appel = (cmd, args) => T.core.invoke(cmd, args);
const $ = (id) => document.getElementById(id);
const el = (tag, cls, texte) => { const e = document.createElement(tag); if (cls) e.className = cls; if (texte != null) e.textContent = texte; return e; };
const mo = (o) => o == null ? '—' : o >= 1073741824 ? (o / 1073741824).toFixed(1).replace('.', ',') + ' Go' : Math.round(o / 1048576) + ' Mo';
const fmt = {
  demarrage_ms: (v) => v == null ? '—' : (v / 1000).toFixed(2).replace('.', ',') + ' s',
  memoire_mo: (v) => v == null ? '—' : Math.round(v) + ' Mo',
  processeur_pct: (v) => v == null ? '—' : v.toFixed(1).replace('.', ',') + ' %',
  taille_mo: (v) => v == null ? '—' : Math.round(v) + ' Mo',
};
const LIGNES = [['demarrage_ms', 'Démarrage (fenêtre)'], ['memoire_mo', 'Mémoire après 15 s'], ['processeur_pct', 'Processeur au repos'], ['taille_mo', 'Taille sur le disque']];

async function afficherVersions(liste) {
  const c = $('cartes'); c.replaceChildren();
  for (const v of liste || await appel('versions')) {
    const carte = el('div', 'carte');
    carte.append(el('span', 'moteur', v.moteur), el('h3', null, v.nom));
    carte.append(el('div', 'doux', v.trouve ? (v.version ? 'Version ' + v.version + ' · ' : '') + mo(v.taille) : 'Pas trouvée sur ce PC'));
    if (v.exe) carte.append(el('div', 'chemin', v.exe));
    const b = el('div', 'boutons');
    const ouvrir = el('button', 'principal', 'Ouvrir'); ouvrir.disabled = !v.trouve;
    ouvrir.addEventListener('click', () => appel('lancer', { cle: v.cle }).catch((e) => alert(e)));
    const choisir = el('button', null, v.trouve ? 'Changer…' : 'Choisir le programme…');
    choisir.addEventListener('click', async () => afficherVersions(await appel('choisir', { cle: v.cle }).catch(() => null)));
    b.append(ouvrir, choisir); carte.append(b); c.append(carte);
  }
}

// Score « benchmark » : pour chaque mesure, meilleure valeur / valeur de la version (1 = la meilleure),
// moyenne géométrique sur les mesures disponibles, × 1000. Plus haut = mieux.
function scores(r) {
  const out = {};
  for (const v of r.resultats) {
    const parts = [];
    for (const [k] of LIGNES) {
      const vals = r.resultats.map((x) => x[k]).filter((x) => x != null && x > 0);
      if (vals.length < 2 || v[k] == null || v[k] <= 0) continue;
      parts.push(Math.min(...vals) / v[k]);
    }
    out[v.cle] = parts.length ? Math.round(1000 * Math.exp(parts.reduce((a, b) => a + Math.log(b), 0) / parts.length)) : null;
  }
  return out;
}

function tableau(r) {
  const box = el('div');
  if (r.invisible) box.append(el('p', 'doux', 'Benchmark invisible (versions lancées réduites) · ' + r.essais + ' essai(s) par version, médiane.'));
  const sc = scores(r), max = Math.max(...Object.values(sc).filter((x) => x != null), 1);
  const ordre = [...r.resultats].sort((a, b) => (sc[b.cle] || 0) - (sc[a.cle] || 0));
  const grille = el('div', 'scores');
  ordre.forEach((v, i) => {
    const c = el('div', 'score' + (i === 0 && sc[v.cle] != null ? ' premier' : ''));
    c.append(el('div', 'rang', (i + 1) + (i ? 'e' : 'er') + ' · ' + v.moteur), el('h3', null, v.nom), el('div', 'chiffre', sc[v.cle] == null ? '—' : String(sc[v.cle])));
    const b = el('div', 'fond'); const bi = el('i'); bi.style.width = ((sc[v.cle] || 0) / max * 100) + '%'; b.append(bi);
    const lb = el('div', 'ligne-barre'); lb.style.gridTemplateColumns = '1fr'; lb.append(b); c.append(lb, el('div', 'doux', 'points (1000 = la meilleure partout)'));
    grille.append(c);
  });
  box.append(grille);
  for (const [k, nom] of LIGNES) {
    const vals = r.resultats.map((v) => v[k]).filter((x) => x != null);
    if (!vals.length) continue;
    const m = el('div', 'metrique'); m.append(el('h3', null, nom + ' (moins = mieux)'));
    const haut = Math.max(...vals), bas = Math.min(...vals);
    for (const v of r.resultats) {
      const l = el('div', 'ligne-barre' + (vals.length > 1 && v[k] === bas ? ' meilleur' : ''));
      const f = el('div', 'fond'), i = el('i'); i.style.width = v[k] == null ? '0' : Math.max(2, v[k] / haut * 100) + '%'; f.append(i);
      l.append(el('span', null, v.nom), f, el('span', 'val', fmt[k](v[k])));
      m.append(l);
    }
    box.append(m);
  }
  for (const v of r.resultats) for (const e of v.erreurs || []) box.append(el('p', 'erreur', v.nom + ' : ' + e));
  const c = r.comparaison;
  if (c) {
    const d = el('div', 'verdict');
    d.append(el('b', null, 'Diamond (Rust) comparé à ' + c.contre + ' (Electron) : '));
    const parts = [['demarrage', 'démarrage'], ['memoire', 'mémoire'], ['processeur', 'processeur'], ['taille', 'taille']].filter(([k]) => c[k] != null);
    parts.forEach(([k, nom], i) => {
      const x = c[k], b = el('b', x <= -5 ? 'bon' : x >= 5 ? 'mauvais' : null, (x > 0 ? '+' : '') + String(x).replace('.', ',') + ' %');
      d.append(document.createTextNode((i ? ' · ' : '') + nom + ' '), b);
    });
    d.append(el('div', 'doux', 'Négatif = Diamond fait mieux. Écart de moins de 5 % : pas de différence nette.'));
    box.append(d);
  }
  return box;
}

async function afficherHistorique() {
  const h = await appel('historique'), box = $('historique');
  if (!h.length) return;
  box.replaceChildren();
  for (const r of h) {
    const ligne = el('div', 'hist');
    const sc = scores(r), gagnant = r.resultats.filter((v) => sc[v.cle] != null).sort((a, b) => sc[b.cle] - sc[a.cle])[0];
    ligne.append(el('span', null, new Date(r.date).toLocaleString('fr-FR') + ' · ' + r.essais + ' essai(s)' + (gagnant ? ' · 1er : ' + gagnant.nom + ' (' + sc[gagnant.cle] + ' pts)' : '')));
    const voir = el('button', null, 'Voir'); voir.addEventListener('click', () => { $('resultat').replaceChildren(tableau(r)); $('resultat').scrollIntoView({ behavior: 'smooth' }); });
    ligne.append(voir); box.append(ligne);
  }
}

$('demarrer').addEventListener('click', async () => {
  $('demarrer').disabled = true; $('stop').hidden = false; $('resultat').replaceChildren(); $('barre').hidden = false; $('barreIn').style.width = '0';
  $('etat').textContent = 'Préparation…'; fait = 0;
  try {
    const r = await appel('tester', { essais: Number($('essais').value), invisible: $('invisible').checked });
    $('etat').textContent = 'Test terminé.';
    $('resultat').replaceChildren(tableau(r));
    afficherHistorique();
  } catch (e) { $('etat').textContent = String(e); }
  $('demarrer').disabled = false; $('stop').hidden = true; $('barre').hidden = true;
});
$('stop').addEventListener('click', () => { appel('arreter'); $('etat').textContent = 'Arrêt après la mesure en cours…'; });
let fait = 0;
T.event.listen('progression', (e) => {
  const m = e.payload, n = document.querySelectorAll('.carte').length || 3;
  fait++; $('barreIn').style.width = Math.min(100, (fait - 1) / (m.total * n) * 100) + '%';
  $('etat').textContent = `Mesure ${fait} : ${m.nom}, essai ${m.essai} / ${m.total} (environ 20 s)…`;
});

afficherVersions(); afficherHistorique();

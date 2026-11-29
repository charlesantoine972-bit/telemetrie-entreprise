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

function tableau(r) {
  const box = el('div');
  const t = el('table'), tete = el('tr');
  tete.append(el('th', null, ''));
  for (const v of r.resultats) tete.append(el('th', null, v.nom + ' (' + v.moteur + ')'));
  t.append(tete);
  for (const [k, nom] of LIGNES) {
    const tr = el('tr'); tr.append(el('td', null, nom));
    const vals = r.resultats.map((v) => v[k]).filter((x) => x != null);
    const min = vals.length > 1 ? Math.min(...vals) : null;
    for (const v of r.resultats) tr.append(el('td', v[k] != null && v[k] === min ? 'meilleur' : null, fmt[k](v[k])));
    t.append(tr);
  }
  box.append(t);
  for (const v of r.resultats) for (const e of v.erreurs || []) box.append(el('p', 'erreur', v.nom + ' : ' + e));
  const c = r.comparaison;
  if (c) {
    const d = el('div', 'verdict');
    d.append(el('b', null, 'Diamond (Rust) comparé à ' + c.contre + ' (Electron) : '));
    const parts = [['demarrage', 'démarrage'], ['memoire', 'mémoire'], ['processeur', 'processeur'], ['taille', 'taille']]
      .filter(([k]) => c[k] != null);
    parts.forEach(([k, nom], i) => {
      const x = c[k], b = el('b', x <= -5 ? 'bon' : x >= 5 ? 'mauvais' : null, (x > 0 ? '+' : '') + String(x).replace('.', ',') + ' %');
      d.append(document.createTextNode((i ? ' · ' : '') + nom + ' '), b);
    });
    d.append(el('div', 'doux', 'Négatif = Diamond fait mieux (moins de temps, de mémoire, de processeur, de place). Écart de moins de 5 % : pas de différence nette.'));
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
    ligne.append(el('span', null, new Date(r.date).toLocaleString('fr-FR') + ' · ' + r.essais + ' essai(s) par version'));
    const voir = el('button', null, 'Voir'); voir.addEventListener('click', () => { $('resultat').replaceChildren(tableau(r)); $('resultat').scrollIntoView({ behavior: 'smooth' }); });
    ligne.append(voir); box.append(ligne);
  }
}

$('demarrer').addEventListener('click', async () => {
  $('demarrer').disabled = true; $('stop').hidden = false; $('resultat').replaceChildren();
  $('etat').textContent = 'Préparation…';
  try {
    const r = await appel('tester', { essais: Number($('essais').value) });
    $('etat').textContent = 'Test terminé.';
    $('resultat').replaceChildren(tableau(r));
    afficherHistorique();
  } catch (e) { $('etat').textContent = String(e); }
  $('demarrer').disabled = false; $('stop').hidden = true;
});
$('stop').addEventListener('click', () => { appel('arreter'); $('etat').textContent = 'Arrêt après la mesure en cours…'; });
T.event.listen('progression', (e) => { const m = e.payload; $('etat').textContent = `Essai ${m.essai} / ${m.total} : ${m.nom} (environ 20 s)…`; });

afficherVersions(); afficherHistorique();

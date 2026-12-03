/* Marketplace (en préparation : visible seulement avec Paramètres → Interface → « Pages en préparation »).
   Fonctions et déclarations déplacées telles quelles depuis app/index.html.
   Le branchement au démarrage (boutons, état initial, premiers affichages) est dans app/demarrage.js. */

/* ---------- Marketplace (catalogue de départ : nos modules) ---------- */
const MK_CATS = { modules: 'Modules du Hub', trucks: 'Camions', cars: 'Cars & bus' };
const MK = [
  { id: 'tablette', name: 'Tablette in-game', author: 'Truck & Coach Hub', cat: 'modules', games: ['ETS2', 'ATS'], version: '1.0 (en préparation)', size: '—',
    desc: 'Mission en cours, collègues en ligne, messages de l\'entreprise, GPS et musique, sur une tablette à ouvrir en jeu.',
    long: 'Une tablette que tu ouvres et refermes en jeu avec une touche. Elle affiche ta mission en cours, les collègues de ton entreprise en ligne, les messages de l\'entreprise et des petites applis. Deux versions : universelle (posée sur l\'écran) ou calée sur l\'écran de ton camion.',
    feat: ['Mission en cours : trajet, reste, arrivée, dégâts, carburant', 'Kilomètres de la session (chargé / à vide) et ton rang', 'Collègues en ligne et messages de l\'entreprise', 'Applis : GPS, lecteur de musique, et plus tard un « App Store »', 'Version calée sur l\'écran du camion, mémorisée par modèle'] },
  { id: 'gps', name: 'Mini-GPS', author: 'Truck & Coach Hub', cat: 'modules', games: ['ETS2', 'ATS'], version: '1.0 (en préparation)', size: '—',
    desc: 'Un petit GPS discret, style TomTom : prochaine direction, distance et temps restants, limitation.',
    long: 'Un petit GPS dans un coin de l\'écran, pour garder l\'essentiel sous les yeux sans ouvrir la carte du jeu. Position, taille et transparence réglables.',
    feat: ['Prochaine direction', 'Distance et temps restants, destination', 'Limitation de vitesse', 'Position, taille et transparence réglables'] }
];
let mkGame = 'all';
// Entrée globale (barre de gauche) : filtre réglé sur le jeu choisi ; un contenu commun aux deux jeux n'apparaît qu'une fois.
function openMarketplace(){
  mkGame = activeGame === 'ats' ? 'ATS' : 'ETS2';
  document.querySelectorAll('#mkGame [data-g]').forEach(x => { const on = x.dataset.g === mkGame; x.classList.toggle('on', on); x.setAttribute('aria-pressed', on ? 'true' : 'false'); });
  go('mk-discover', 'market');
}
/* Market (Diamond 1.2) : une vitrine. Couverture en grand, catégorie, prix, nom · version, phrase, auteur · jeux,
   état écrit (Bientôt, Installé, Mise à jour). Toute la carte ouvre la fiche. */
let mkCat = 'all', mkEtat = 'tous';
const MK_ICONES = {
  tablette: '<rect x="10" y="10" width="130" height="92" rx="12"/><rect x="22" y="22" width="106" height="68" rx="4" fill="currentColor" fill-opacity=".14"/><path d="M34 74l20-22 16 14 22-26 24 34" stroke-linecap="round" stroke-linejoin="round"/>',
  gps: '<path d="M14 104 C44 58 84 96 124 22" stroke-dasharray="8 8" stroke-linecap="round"/><circle cx="124" cy="22" r="9" fill="currentColor"/><path d="M32 88 l-10 18 20-8z" fill="currentColor"/>'
};
const mkVersion = m => m.version.replace(/\s*\(.*\)$/, '');
function mkCard(m){
  return `<article class="mk-carte mk-couv-${escM(m.cat)}">
    <div class="mk-couv" aria-hidden="true"><svg width="150" height="120" viewBox="0 0 150 120" fill="none" stroke="currentColor" stroke-width="3">${MK_ICONES[m.id] || ''}</svg>
      <span class="mk-tag">${escM(MK_CATS[m.cat])}</span><span class="mk-tag mk-gratuit">Gratuit</span></div>
    <div class="mk-carte-b"><h3><button type="button" class="mk-ouvrir" data-mk-item="${m.id}">${escM(m.name)}</button> <span class="muted">· ${escM(mkVersion(m))}</span></h3>
      <p>${escM(m.desc)}</p><span class="muted mk-meta">${escM(m.author)} · ${m.games.join(' / ')}</span>
      <span class="mk-etat mk-bientot">Bientôt</span></div></article>`;
}
// Le Market reste dans l'onglet « Market » de la barre globale (sans menu de gauche) : chaque déplacement garde railVue = 'market'
function bindMkPreview(root){ root.querySelectorAll('[data-mk-item]').forEach(b => b.onclick = () => go('mk-item:' + b.dataset.mkItem, 'market')); }
let mkFrom = 'mk-discover';
function renderMkItem(id){
  const m = MK.find(x => x.id === id); if (!m) return;
  setText('mkItemName', m.name); setText('mkItemKick', MK_CATS[m.cat].toUpperCase()); setText('mkItemCourt', m.desc);
  document.getElementById('mkItemPastilles').innerHTML = `<span class="mk-etat mk-gratuit">Gratuit</span><span class="mk-etat mk-bientot">Bientôt</span><span class="mk-etat">${escM(mkVersion(m))}</span><span class="mk-etat">${m.games.join(' / ')}</span>`;
  setText('mkItemEtat', 'Non installé · ' + mkVersion(m) + (m.size && m.size !== '—' ? ' · ' + m.size : ''));
  setText('mkItemMeta', `${m.author} · ${m.games.join(' / ')}`);
  setText('mkItemDesc', m.long);
  document.getElementById('mkItemFeat').innerHTML = m.feat.map(f => '<li>' + escM(f) + '</li>').join('');
  document.getElementById('mkItemInfo').innerHTML = [['Auteur', m.author], ['Jeux', m.games.join(' / ')], ['Catégorie', MK_CATS[m.cat]], ['Version', m.version], ['Prix', 'Gratuit'], ['Statut', 'Bientôt disponible']]
    .map(([k, v]) => `<div class="mk-info"><span class="muted">${k}</span><b>${escM(v)}</b></div>`).join('');
  const pv = document.getElementById('mkItemPreview'); pv.innerHTML = '';
  if (id === 'tablette') { const c = document.querySelector('#v-tablette .tablet').cloneNode(true); c.querySelectorAll('[id]').forEach(n => n.removeAttribute('id')); pv.appendChild(c); }
  else pv.appendChild(document.getElementById('tplGps').content.cloneNode(true));
}
const MK_FEATURED = ['tablette', 'gps'];
const MK_NEWS = [
  { d: '20/11/2026', t: 'Truck & Coach Tools : supprimer une sauvegarde ou un profil', x: 'Dans Truck & Coach Tools → Sauvegardes, chaque copie faite par le Hub a un bouton « Supprimer », et chaque profil un bouton « Supprimer le profil ». Un profil supprimé reste récupérable dans « Profils supprimés » tant que tu n\'effaces pas ses copies.' },
  { d: '17/11/2026', t: 'Truck & Coach Tools : dupliquer un profil et bilan du profil', x: 'Dans Truck & Coach Tools → Sauvegardes, « Dupliquer » crée une copie de ton profil pour faire des tests sans risque. Dans Truck & Coach Tools → Profil, un bilan en lecture seule montre tes finances, ta flotte et les problèmes à corriger.' },
  { d: '17/11/2026', t: 'Truck & Coach Tools : analyse des sauvegardes', x: 'Dans Truck & Coach Tools → Sauvegardes, le bouton « Analyser » vérifie si les sauvegardes d\'un profil sont corrompues (fichier vide, tronqué, illisible…) sans rien modifier.' },
  { d: '17/11/2026', t: 'Nouvelle couleur et couleur d\'accent au choix', x: 'Le jaune et le bleu laissent place à un orange ambre. Dans Paramètres → Interface, choisis ta couleur d\'accent : pastilles, roue de couleurs ou couleur de Windows.' },
  { d: '17/11/2026', t: 'HUD : seulement quand tu joues', x: 'Le bandeau se cache dans le menu pause, en Alt+Tab, sur le bureau et quand le jeu est réduit. Plugin du jeu mis à jour (1.1.0) : relance le jeu une fois.' },
  { d: '17/11/2026', t: 'Carte en direct', x: 'La vraie carte d\'ETS2 et d\'ATS avec ton camion en direct, ta destination, le tracé de ta session et tes trajets terminés. Hub → Général → Carte.' },
  { d: '17/11/2026', t: 'Accessibilité revue (WCAG 2.1 AA)', x: 'Navigation complète au clavier, lien « Aller au contenu », lecteurs d\'écran (NVDA, Narrateur), contrastes vérifiés dans tous les thèmes, mode Contraste élevé de Windows, une seule couleur d\'action.' },
  { d: '17/11/2026', t: 'Bandeau / HUD en jeu', x: 'Le bandeau par-dessus le jeu est disponible : vitesse, limitation, mode réel / course, distance restante. À activer dans Hub → Entreprise.' },
  { d: '17/11/2026', t: 'Renommer son profil', x: 'Dans Truck & Coach Tools, change le nom de ton profil et de ton entreprise en jeu.' },
  { d: '17/11/2026', t: 'Thèmes et accessibilité', x: 'Thèmes De base, Sombre et Clair, couleurs adaptées au daltonisme, texte agrandi, contraste renforcé.' },
  { d: '17/11/2026', t: 'Coach Tools : carrière car (DLC Coaches)', x: 'XP et compétences car, arrêts de bus, réparation, plein et carte, directement sur tes sauvegardes solo.' },
  { d: '12/11/2026', t: 'Sortie du DLC Coaches', x: 'Les kilomètres en car sont comptés comme ceux en camion, avec leur propre seuil « course » (110 km/h par défaut).' }
];
function renderMkNews(){
  document.getElementById('mkFeatList').innerHTML = MK_FEATURED.map(id => MK.find(x => x.id === id)).filter(Boolean).map(m => `
    <div class="mkfeat" style="flex-direction:column;align-items:flex-start;gap:10px"><span class="lbl">À LA UNE · ${escM(m.author.toUpperCase())}</span>
      <b style="font-size:22px">${escM(m.name)}</b><span class="soft" style="font-size:14px;line-height:1.6">${escM(m.desc)}</span>
      <div style="display:flex;gap:10px"><button class="btn" data-mk-item="${m.id}">Voir l'aperçu</button><button class="btn primary" disabled style="opacity:.6;cursor:not-allowed">Bientôt</button></div></div>`).join('');
  document.getElementById('mkNewsList').innerHTML = MK_NEWS.map(n => `<div class="panel" style="display:flex;gap:16px;align-items:flex-start;padding:14px 18px">
    <span class="muted" style="font-size:12px;white-space:nowrap;padding-top:3px">${n.d}</span><div><b>${escM(n.t)}</b><div class="soft" style="font-size:14px;line-height:1.6;margin-top:3px">${escM(n.x)}</div></div></div>`).join('');
  mkFrom = 'mk-news'; bindMkPreview(document.getElementById('v-mk-news'));
}
function renderMk(){
  const q = (document.getElementById('mkSearch').value || '').toLowerCase();
  const duJeu = MK.filter(m => mkGame === 'all' || m.games.includes(mkGame));
  // Catégories en pastilles, avec leur nombre (jeu choisi)
  const cats = document.getElementById('mkCats');
  if (cats) {
    cats.innerHTML = [['all', 'Tout', duJeu.length]].concat(Object.entries(MK_CATS).map(([k, l]) => [k, l, duJeu.filter(m => m.cat === k).length]))
      .map(([k, l, n]) => `<button type="button" class="mk-chip${mkCat === k ? ' on' : ''}" data-cat="${k}" aria-pressed="${mkCat === k}">${escM(l)} <span>${n}</span></button>`).join('');
    cats.querySelectorAll('[data-cat]').forEach(b => { b.onclick = () => { mkCat = b.dataset.cat; renderMk(); document.querySelector(`#mkCats [data-cat="${mkCat}"]`).focus(); }; });
  }
  const list = duJeu.filter(m => (mkCat === 'all' || m.cat === mkCat) && (!q || (m.name + ' ' + m.desc).toLowerCase().includes(q)));
  const g = document.getElementById('mkGrid');
  // Rien n'est encore installable : « Installés » et « Mises à jour » sont vides pour l'instant
  const vide = mkEtat === 'installes' ? 'Aucun contenu installé depuis la Marketplace pour l’instant. Les premiers modules (mini-GPS, tablette) arrivent bientôt.'
    : mkEtat === 'maj' ? 'Tous tes contenus sont à jour.'
    : !list.length ? (q ? 'Aucun contenu ne correspond à ta recherche.' : 'Aucun contenu dans cette catégorie pour l’instant. Elle se remplira avec les contenus de l’équipe et de la communauté.') : '';
  g.innerHTML = vide ? etatVide(vide) : list.map(mkCard).join('');
  bindMkPreview(g);
}
function renderMkCat(cat){
  document.getElementById('mkCatTitle').textContent = MK_CATS[cat] || 'Catégorie';
  const list = MK.filter(m => m.cat === cat);
  const g = document.getElementById('mkCatGrid');
  g.innerHTML = list.map(mkCard).join(''); bindMkPreview(g);
  document.getElementById('mkCatEmpty').classList.toggle('hidden', list.length > 0);
}

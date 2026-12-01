/* Paramètres → Audio (fonctionnel). Sons de l'appli fabriqués par Web Audio (aucun fichier son),
   annonces vocales par la synthèse vocale du système (speechSynthesis) quand elle existe.
   tchSon(type) : 'notification' (son choisi), 'klaxon', 'carillon', 'bip', 'vitesse', 'alerte'.
   tchDire(texte) : lit le texte à voix haute si « Lire les alertes à voix haute » est actif.
   Clés partagées (store) : audio.sons (bool), audio.volume (0-100), audio.annonces (bool), audio.voix (nom). */

// Notes de chaque son : [fréquence Hz, début s, durée s, forme]
const AU_SONS = {
  klaxon: [[311, 0, 0.32, 'sawtooth'], [370, 0, 0.32, 'sawtooth']],
  carillon: [[880, 0, 0.5, 'sine'], [659, 0.18, 0.7, 'sine']],
  bip: [[1000, 0, 0.12, 'square']],
  vitesse: [[1200, 0, 0.1, 'square'], [1200, 0.18, 0.1, 'square']],
};
// Volume final (0 à 1) : volume général × volume du type × baisse quand le jeu est au premier plan.
function auVolume(general, special, jeuDevant, baisser){
  const v = Math.max(0, Math.min(100, Number(general) || 0)) / 100 * Math.max(0, Math.min(100, Number(special) || 0)) / 100;
  return Math.round(v * (jeuDevant && baisser ? 0.4 : 1) * 1000) / 1000;
}
const auJeuDevant = () => !!(plReleve && plReleve.connected && plReleve.live && plReleve.live.focused !== false && !plReleve.live.paused);

let auCtx = null;
function auContexte(){
  const C = typeof window !== 'undefined' && (window.AudioContext || window.webkitAudioContext);
  if (!C) return null;
  if (!auCtx) { try { auCtx = new C(); auSortie(plGet('audio.sortie')); } catch { auCtx = null; } }
  if (auCtx && auCtx.state === 'suspended') auCtx.resume().catch(() => {});
  return auCtx;
}
function tchSon(type){
  if (!plGet('audio.sons')) return false;
  const nom = type === 'notification' ? plGet('audio.sonNotif') : type === 'alerte' ? 'carillon' : type;
  const notes = AU_SONS[nom]; if (!notes) return false;
  const special = type === 'vitesse' ? plGet('notifs.volumeAlertes') : 100;
  const vol = auVolume(plGet('audio.volume'), special, auJeuDevant(), plGet('audio.baisser'));
  const ctx = auContexte(); if (!ctx || vol <= 0) return false;
  const t0 = ctx.currentTime + 0.01;
  for (const [f, debut, duree, forme] of notes) {
    const o = ctx.createOscillator(), g = ctx.createGain();
    o.type = forme; o.frequency.value = f;
    g.gain.setValueAtTime(0.0001, t0 + debut);
    g.gain.exponentialRampToValueAtTime(Math.max(0.0002, vol * 0.25), t0 + debut + 0.02);
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + debut + duree);
    o.connect(g).connect(ctx.destination);
    o.start(t0 + debut); o.stop(t0 + debut + duree + 0.05);
  }
  return true;
}
const auVoixDispo = () => typeof window !== 'undefined' && 'speechSynthesis' in window && typeof SpeechSynthesisUtterance === 'function';
function auVoixListe(){ try { return auVoixDispo() ? window.speechSynthesis.getVoices() : []; } catch { return []; } }
function tchDire(texte){
  if (!plGet('audio.annonces') || !auVoixDispo() || !texte) return false;
  const u = new SpeechSynthesisUtterance(String(texte).slice(0, 300));
  const voix = auVoixListe(), nom = plGet('audio.voix');
  u.voice = voix.find(v => v.name === nom) || voix.find(v => /^fr/i.test(v.lang)) || null;
  u.lang = u.voice ? u.voice.lang : 'fr-FR';
  u.volume = auVolume(plGet('audio.volume'), 100, auJeuDevant(), plGet('audio.baisser'));
  try { window.speechSynthesis.speak(u); return true; } catch { return false; }
}
// Sortie choisie (Chrome / WebView2 : AudioContext.setSinkId). '' = sortie par défaut du système.
const auSortieDispo = () => typeof window !== 'undefined' && !!(window.AudioContext && AudioContext.prototype.setSinkId)
  && !!(navigator.mediaDevices && navigator.mediaDevices.enumerateDevices);
function auSortie(id){ if (auCtx && auCtx.setSinkId) auCtx.setSinkId(id || '').catch(() => {}); }

/* ---------- Page ---------- */
function auRemplirVoix(s){
  const voix = auVoixListe().slice().sort((a, b) => (/^fr/i.test(b.lang) ? 1 : 0) - (/^fr/i.test(a.lang) ? 1 : 0));
  const choix = plGet('audio.voix');
  s.textContent = '';
  s.append(pbEl('option', { value: '', text: 'Voix française par défaut', selected: !choix }));
  for (const v of voix) s.append(pbEl('option', { value: v.name, text: `${v.name} (${v.lang})`, selected: v.name === choix }));
}
async function auRemplirSorties(s){
  let l = [];
  try { l = (await navigator.mediaDevices.enumerateDevices()).filter(d => d.kind === 'audiooutput' && d.deviceId && !['default', 'communications'].includes(d.deviceId)); } catch {}
  const choix = plGet('audio.sortie');
  s.textContent = '';
  s.append(pbEl('option', { value: '', text: 'Périphérique par défaut', selected: !choix }));
  l.forEach((d, i) => s.append(pbEl('option', { value: d.deviceId, text: d.label || 'Sortie ' + (i + 1), selected: d.deviceId === choix })));
}
PL_PAGES.audio = () => {
  const page = plActiverPage('audio'); if (!page) return;
  const voixOk = auVoixDispo(), sortieOk = auSortieDispo(), sonsOk = !!(window.AudioContext || window.webkitAudioContext);
  const selVoix = plListe('Voix', [['', 'Voix française par défaut']], '', v => { plSet('audio.voix', v); tchDire('Voici la voix choisie.'); }, { off: !voixOk });
  const selSortie = plListe('Périphérique audio', [['', 'Périphérique par défaut']], '', v => { plSet('audio.sortie', v); auSortie(v); tchSon('notification'); }, { off: !sortieOk });
  if (voixOk) { auRemplirVoix(selVoix); try { window.speechSynthesis.addEventListener('voiceschanged', () => auRemplirVoix(selVoix)); } catch {} }
  if (sortieOk) auRemplirSorties(selSortie);
  const msg = plInfo('', 'auMsg');
  plGroupes(page, [
    plGroupe('Sons de l’appli', [
      plLigne('Activer les sons', sonsOk ? 'Interrupteur général des sons de l’appli. Les annonces vocales ont leur propre interrupteur, plus bas.' : 'Ce système ne permet pas de jouer des sons.', plSwitch('Activer les sons', plGet('audio.sons'), v => plSet('audio.sons', v)), { off: !sonsOk }),
      plLigne('Volume général', 'Indépendant du volume du jeu.', plCurseur('Volume général', 0, 100, plGet('audio.volume'), ' %', v => { plSet('audio.volume', v); tchSon('notification'); })),
      plLigne('Son des notifications', 'Le petit son joué avec une notification.',
        plListe('Son des notifications', [['klaxon', 'Klaxon court'], ['carillon', 'Carillon'], ['bip', 'Bip'], ['aucun', 'Aucun']], plGet('audio.sonNotif'), v => { plSet('audio.sonNotif', v); tchSon('notification'); })),
      plLigne('Écouter', 'Joue le son choisi.', [msg, plBouton('Écouter', () => {
        const ok = tchSon('notification');
        plDire(msg, ok ? '' : !plGet('audio.sons') ? 'Les sons sont coupés.' : plGet('audio.sonNotif') === 'aucun' ? 'Aucun son choisi.' : 'Le son n’a pas pu être joué.');
      })], { off: !sonsOk }),
    ]),
    plGroupe('Annonces vocales', [
      plLigne('Lire les alertes à voix haute', voixOk ? 'Pause, carburant, livraison : annoncés par la voix du système.' : 'Ce système n’a pas de synthèse vocale utilisable par l’appli.',
        plSwitch('Lire les alertes à voix haute', plGet('audio.annonces'), v => { plSet('audio.annonces', v); if (v) tchDire('Les annonces vocales sont activées.'); }), { off: !voixOk }),
      plLigne('Voix', voixOk ? 'Une des voix installées sur ce PC.' : 'Aucune voix disponible.', selVoix, { off: !voixOk }),
    ]),
    plGroupe('Sortie', [
      plLigne('Périphérique audio', sortieOk ? 'Haut-parleurs, casque… Les annonces vocales passent toujours par la sortie par défaut du système.' : 'Ce système ne permet pas de choisir la sortie ici : le son passe par la sortie par défaut.', selSortie, { off: !sortieOk }),
      plLigne('Baisser les sons quand le jeu est au premier plan', 'Pour ne pas couvrir le moteur et la radio du jeu (le jeu dit s’il est au premier plan).',
        plSwitch('Baisser les sons quand le jeu est au premier plan', plGet('audio.baisser'), v => plSet('audio.baisser', v))),
    ]),
  ]);
};

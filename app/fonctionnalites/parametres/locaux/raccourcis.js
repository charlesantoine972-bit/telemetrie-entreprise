/* Paramètres → Raccourcis clavier (fonctionnels).
   - Dans l'appli : écouteur keydown (rechercher un réglage, changer de jeu, ouvrir la carte) ; Échap reste fixe.
   - Pendant le jeu (Diamond) : raccourcis globaux enregistrés par le cœur Rust (tauri-plugin-global-shortcut),
     qui envoie l'action à la fenêtre (window.tel.locaux.onRaccourci). Version classique : indisponibles.
   Une touche = { ctrl, alt, shift, code } avec Ctrl ou Alt, et une lettre, un chiffre ou F1 à F12. */

const RC_DEFAUTS = {
  chercher: { ctrl: true, alt: false, shift: false, code: 'KeyF' },
  jeu: { ctrl: true, alt: false, shift: false, code: 'KeyG' },
  carte: { ctrl: true, alt: false, shift: false, code: 'KeyM' },
  hud: { ctrl: true, alt: true, shift: false, code: 'KeyH' },
  bandeau: { ctrl: true, alt: true, shift: false, code: 'KeyB' },
};
const RC_CODE = /^(Key[A-Z]|Digit[0-9]|F([1-9]|1[0-2]))$/;
// Touche d'un évènement clavier, ou null (touche seule, modificateur seul, touche non prise en charge).
function rcDepuisEvenement(e){
  if (!e || !RC_CODE.test(e.code || '') || !(e.ctrlKey || e.altKey)) return null;
  return { ctrl: !!e.ctrlKey, alt: !!e.altKey, shift: !!e.shiftKey, code: e.code };
}
function rcTexte(c){
  if (!c) return '—';
  const t = c.code.replace(/^Key|^Digit/, '');
  return [c.ctrl && 'Ctrl', c.alt && 'Alt', c.shift && 'Maj', t].filter(Boolean).join(' + ');
}
const rcEgal = (a, b) => !!a && !!b && a.code === b.code && !!a.ctrl === !!b.ctrl && !!a.alt === !!b.alt && !!a.shift === !!b.shift;
function rcToutes(){
  const l = Object.assign({}, RC_DEFAUTS, store.get('raccourcis', {}));
  if (plPrefs) { if (plPrefs.toucheHud) l.hud = plPrefs.toucheHud; if (plPrefs.toucheBandeau) l.bandeau = plPrefs.toucheBandeau; }
  return l;
}
// Action déjà prise par cette touche (autre que `sauf`), ou null.
function rcConflit(touches, c, sauf){ return Object.keys(touches).find(k => k !== sauf && rcEgal(touches[k], c)) || null; }
const RC_NOMS = { chercher: 'Rechercher un réglage', jeu: 'Changer de jeu', carte: 'Ouvrir la carte', hud: 'Afficher / masquer le HUD', bandeau: 'Bandeau suivant' };

/* ---------- Actions ---------- */
function rcRail(nom){ const b = document.querySelector(`.railbtn[data-rail="${nom}"]`); if (b) b.click(); }
const RC_ACTIONS = {
  chercher: () => {
    if (typeof state === 'undefined' || state.view !== 'reglages') rcRail('settings');
    setTimeout(() => { const q = document.getElementById('optQuery'); if (q) { q.focus(); q.select(); } }, 60);
  },
  jeu: () => { if (typeof showLauncher === 'function') showLauncher(true); },
  carte: () => rcRail('map'),
  hud: () => { const s = document.getElementById('hudOn'); if (!s) return; s.checked = !s.checked; s.dispatchEvent(new Event('change')); announce(s.checked ? 'HUD affiché.' : 'HUD masqué.'); },
  bandeau: () => {
    if (typeof hudSt === 'undefined' || typeof hudSave !== 'function') return;
    const profil = plReleve && plReleve.vehicleType === 'car' ? 'bus' : 'truck';
    const styles = typeof HUD_SELECTABLE_STYLES !== 'undefined' ? HUD_SELECTABLE_STYLES : ['bandeau'];
    const suivant = styles[(styles.indexOf(hudSt[profil].style) + 1) % styles.length];
    hudSave({ opt: { style: suivant } }, profil);
    announce('Bandeau : ' + ((typeof HUD_STYLES !== 'undefined' && HUD_STYLES[suivant]) || suivant) + '.');
  },
};
let rcCapture = null;   // fonction qui attend la prochaine touche (bouton « Modifier »)
function rcClavier(e){
  if (rcCapture) { rcCapture(e); return; }
  const m = document.getElementById('modal'); if (m && !m.classList.contains('hidden')) return;
  const c = rcDepuisEvenement(e); if (!c) return;
  const t = rcToutes();
  const a = ['chercher', 'jeu', 'carte'].find(k => rcEgal(t[k], c));
  if (!a) return;
  e.preventDefault(); e.stopPropagation();
  RC_ACTIONS[a]();
}
PL_DEMARRAGES.push(() => {
  document.addEventListener('keydown', rcClavier, true);
  const ecoute = plTel('locaux.onRaccourci');
  if (ecoute) ecoute(a => { if (RC_ACTIONS[a] && (a === 'hud' || a === 'bandeau')) RC_ACTIONS[a](); });
});

/* ---------- Page ---------- */
function rcTouche(action, msg, o = {}){
  const kbd = pbEl('kbd', { class: 'pb-key', text: rcTexte(rcToutes()[action]), 'data-rc': action });
  const b = plBouton('Modifier', (bouton) => new Promise(fin => {
    const avant = kbd.textContent;
    kbd.textContent = '…'; bouton.textContent = 'Appuie sur les touches…';
    plDire(msg, 'Appuie sur la nouvelle combinaison, ou Échap pour annuler.');
    rcCapture = async (e) => {
      if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key)) return;   // on attend la touche principale
      e.preventDefault(); e.stopPropagation();
      rcCapture = null; bouton.textContent = 'Modifier';
      const c = rcDepuisEvenement(e);
      if (e.key === 'Escape' || !c) {
        kbd.textContent = avant;
        plDire(msg, e.key === 'Escape' ? 'Modification annulée.' : 'Touche refusée : il faut Ctrl ou Alt avec une lettre, un chiffre ou F1 à F12.');
        return fin();
      }
      const autre = rcConflit(rcToutes(), c, action);
      if (autre) { kbd.textContent = avant; plDire(msg, `${rcTexte(c)} sert déjà à « ${RC_NOMS[autre]} ».`); return fin(); }
      const r = await rcEnregistrer({ [action]: c });
      kbd.textContent = rcTexte(rcToutes()[action]);
      plDire(msg, r.ok ? `${RC_NOMS[action]} : ${rcTexte(c)}.` + (r.avertissement ? ' ' + r.avertissement : '') : r.error);
      fin();
    };
  }), { off: o.off });
  b.setAttribute('aria-label', 'Modifier : ' + RC_NOMS[action]);
  return pbEl('span', { class: 'pb-touche' }, kbd, b);
}
async function rcEnregistrer(t){
  const appli = Object.fromEntries(Object.entries(t).filter(([k]) => ['chercher', 'jeu', 'carte'].includes(k)));
  if (Object.keys(appli).length) store.set('raccourcis', Object.assign(store.get('raccourcis', {}), appli));
  const patch = {};
  if (t.hud) patch.toucheHud = t.hud;
  if (t.bandeau) patch.toucheBandeau = t.bandeau;
  if (!Object.keys(patch).length) return { ok: true };
  return plPrefsEcrire(patch);
}
function rcRafraichir(page){ const t = rcToutes(); page.querySelectorAll('kbd[data-rc]').forEach(k => { k.textContent = rcTexte(t[k.dataset.rc]); }); }
PL_PAGES.raccourcis = () => {
  const page = plActiverPage('raccourcis'); if (!page) return;
  const jeuOk = !!plTel('locaux.setPreferences');
  const msg = plInfo('', 'rcMsg'), msgJeu = plInfo('', 'rcMsgJeu');
  const actifJeu = plSwitch('Activer les raccourcis en jeu', false, async (v, i) => {
    const r = await plPrefsEcrire({ raccourcisJeu: v });
    if (!r.ok) { i.checked = !v; plDire(msgJeu, r.error); return; }
    plDire(msgJeu, r.avertissement || (v ? 'Raccourcis en jeu activés.' : 'Raccourcis en jeu désactivés.'));
  }, { off: !jeuOk, id: 'rcJeu' });
  plGroupes(page, [
    plGroupe('Dans l’appli', [
      plLigne('Rechercher un réglage', 'Place le curseur dans la recherche des paramètres.', rcTouche('chercher', msg)),
      plLigne('Quitter les paramètres', 'Revient à la page d’où tu viens. Cette touche ne change pas.', pbEl('span', { class: 'pb-touche' }, pbEl('kbd', { class: 'pb-key', text: 'Échap' }))),
      plLigne('Changer de jeu', 'Revient au choix ETS2 / ATS.', rcTouche('jeu', msg)),
      plLigne('Ouvrir la carte', 'Va directement à la carte.', [rcTouche('carte', msg), msg]),
    ]),
    plGroupe('Pendant le jeu', [
      plLigne('Activer les raccourcis en jeu', jeuOk ? 'Les touches ci-dessous marchent même quand le jeu est au premier plan.' : plIndispo(), [msgJeu, actifJeu], { off: !jeuOk }),
      plLigne('Afficher / masquer le HUD', 'Le bandeau par-dessus le jeu.', rcTouche('hud', msgJeu, { off: !jeuOk }), { off: !jeuOk }),
      plLigne('Bandeau suivant', 'Passe d’un affichage du bandeau à l’autre (camion ou car, selon le véhicule).', rcTouche('bandeau', msgJeu, { off: !jeuOk }), { off: !jeuOk }),
    ]),
    plGroupe('Remise à zéro', [
      plLigne('Raccourcis par défaut', 'Remet toutes les touches ci-dessus comme au départ.', plBouton('Réinitialiser', async () => {
        store.set('raccourcis', {});
        const r = jeuOk ? await rcEnregistrer({ hud: RC_DEFAUTS.hud, bandeau: RC_DEFAUTS.bandeau }) : { ok: true };
        rcRafraichir(page);
        plDire(msg, r.ok ? 'Raccourcis remis par défaut.' : r.error);
      })),
    ]),
  ]);
  PL_DEMARRAGES.push(() => { const i = document.getElementById('rcJeu'); if (i && plPrefs) i.checked = !!plPrefs.raccourcisJeu; rcRafraichir(page); });
};

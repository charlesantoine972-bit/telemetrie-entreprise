/* Barre d'état en bas des pages (refonte Diamond 1.1) : recopie les pastilles de l'Accueil (jeu, plugin, HUD),
   mises à jour par leurs propres modules, et affiche le Mode réaliste du jeu choisi. Ne calcule rien d'autre. */
function majBarreEtat(){
  const copie = (src, dst) => { const s = document.getElementById(src), d = document.getElementById(dst); if (s && d && d.innerHTML !== s.innerHTML) d.innerHTML = s.innerHTML; };
  copie('hGame', 'beJeu'); copie('hPlugin', 'bePlugin'); copie('hHud', 'beHud');
  const r = document.getElementById('beRealiste');
  if (!r || typeof modesDe !== 'function' || typeof jeuModes !== 'function') return;
  let on = false; try { on = !!modesDe(jeuModes()).realiste; } catch { /* modes pas encore prêts */ }
  const t = 'Mode réaliste : ' + (on ? 'activé' : 'désactivé');
  if (r.textContent !== t) r.textContent = t;
  r.classList.toggle('on', on);
}
document.addEventListener('DOMContentLoaded', () => {
  const obs = new MutationObserver(majBarreEtat);
  ['hGame', 'hPlugin', 'hHud'].forEach(id => { const el = document.getElementById(id); if (el) obs.observe(el, { childList: true, characterData: true, subtree: true }); });
  majBarreEtat();
  setInterval(majBarreEtat, 1000);   // Mode réaliste : changé depuis Modes de jeu ou en changeant de jeu
});

const HUD_STYLES = { bandeau: 'Bandeau', compact: 'Compact', tableau: 'Tableau de bord', minimal: 'Minimal', navigation: 'Navigation' };
const HUD_SELECTABLE_STYLES = ['bandeau', 'navigation'];
function hudRender(root, d){
  const q = k => root.querySelector('[data-h="' + k + '"]');
  const fmt = (n, dd = 0) => Number(n || 0).toLocaleString('fr-FR', { maximumFractionDigits: dd, minimumFractionDigits: dd });
  const o = d.options || {};
  root.className = 'hud s-' + (HUD_STYLES[o.style] && HUD_SELECTABLE_STYLES.includes(o.style) ? o.style : 'bandeau');
  root.style.setProperty('--op', (o.opacity || 82) / 100);
  const scale = [80, 100, 120].includes(Number(o.scale)) ? Number(o.scale) : 100;
  root.style.transform = `scale(${scale / 100})`;
  root.style.transformOrigin = o.position === 'bas' ? 'bottom center' : 'top center';
  q('logo').classList.toggle('off', o.logo === false);
  const L = d.live || {}, th = d.thresholds || { limit: 100, pct: 5 };
  const U = (typeof UNITS!=='undefined'?UNITS:{speed:x=>x*3.6,dist:x=>x,vol:x=>x,sp:'km/h',d:'km',v:'L'});
  const kmh = Math.round((L.speed || 0) * 3.6);
  q('speed').textContent = Math.abs(Math.round(U.speed(L.speed || 0)));
  q('sp').classList.toggle('over', kmh > th.limit);
  const lim = Math.round((L.speedLimit || 0) * 3.6);
  q('lim').textContent = Math.round(U.speed(L.speedLimit || 0)); q('lim').classList.toggle('off', !lim);
  // Compteurs de l’appli seulement s’ils concernent la mission affichée par le jeu
  const j = d.mission && !d.mission.tracked ? null : d.job, m = q('mode');
  m.className = 'mode ' + (!j ? 'none' : j.mode === 'course' ? 'race' : 'real');
  m.textContent = !j ? 'SANS MISSION' : j.mode === 'course' ? '⚑ COURSE · ' + fmt(j.overPct, 0) + ' %' : '✓ RÉEL';
  root.classList.toggle('race', !!j && j.mode === 'course');
  q('kLeft').classList.toggle('off', !(L.navDistance > 0));
  q('left').textContent = fmt(U.dist((L.navDistance || 0) / 1000), 0) + ' ' + U.d;
  q('kKm').classList.toggle('off', !j);
  if (j) q('km').textContent = fmt(U.dist(j.loaded), 1) + ' ' + U.d + ' chargés';
  hudMission(root, d);
  hudTruck(root, d);
  hudCoach(root, d);
  // Ne jamais couper le bandeau : si l'écran est trop étroit pour la taille choisie, on réduit.
  const room = (typeof window !== 'undefined' && window.innerWidth || 0) - 16, wide = (root.offsetWidth || 0) * scale / 100;
  if (room > 0 && wide > room) root.style.transform = `scale(${(room / root.offsetWidth).toFixed(3)})`;
  q('today').textContent = fmt(U.dist((d.today && (d.today.loaded + d.today.empty)) || 0), 0) + ' ' + U.d;
  hudAlerte(root, d);
}
// Alerte des Paramètres → Notifications (« Afficher les alertes dans le bandeau », Diamond) : une petite
// bulle sous le bandeau (au-dessus s'il est en bas), avec le style du bandeau. d.alerte = { titre, texte }.
function hudAlerte(root, d){
  if (typeof document === 'undefined' || !document.body) return;
  let a = document.getElementById('hudAlerte');
  if (!d.alerte) { if (a) a.style.display = 'none'; return; }
  if (!a) {
    a = document.createElement('div'); a.id = 'hudAlerte'; a.className = 'hud s-bandeau'; a.setAttribute('role', 'status');
    const k = document.createElement('div'); k.className = 'k';
    k.append(document.createElement('span'), document.createElement('b'));
    a.append(k); document.body.append(a);
    Object.assign(a.style, { position: 'fixed', left: '50%', transform: 'translateX(-50%)', height: 'auto', padding: '8px 16px' });
  }
  a.style.display = '';
  a.style.setProperty('--op', ((d.options || {}).opacity || 82) / 100);
  a.querySelector('span').textContent = d.alerte.titre || '';
  a.querySelector('b').textContent = d.alerte.texte || '';
  const r = root.getBoundingClientRect(), bas = (d.options || {}).position === 'bas';
  a.style.top = bas ? '' : Math.round(r.bottom + 8) + 'px';
  a.style.bottom = bas ? Math.round(window.innerHeight - r.top + 8) + 'px' : '';
}



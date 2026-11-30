/* Utilitaires communs : formats, mémoire locale (store), textes, échappement, accessibilité, fenêtre de confirmation.
   Fonctions et déclarations déplacées telles quelles depuis app/index.html.
   Le branchement au démarrage (boutons, état initial, premiers affichages) est dans app/demarrage.js. */

const fmt = n => n.toLocaleString('fr-FR');
/* ---------- côtés (Hub / Marketplace), catégories dépliables, écran de lancement ---------- */
const store = { get(k, d){ try { const v = localStorage.getItem('tch.' + k); return v === null ? d : JSON.parse(v); } catch { return d; } },
                set(k, v){ try { localStorage.setItem('tch.' + k, JSON.stringify(v)); } catch {} } };
// Accessibilité : état « appuyé » des boutons de choix, annonces pour les lecteurs d'écran
function announce(t){ const r = document.getElementById('srLive'); r.textContent = ''; setTimeout(() => { r.textContent = t; }, 60); }
function syncPressed(root){ (root || document).querySelectorAll('.seg button, .sideswitch button').forEach(b => b.setAttribute('aria-pressed', b.classList.contains('on') ? 'true' : 'false')); }
/* ---------- Fenêtre de confirmation ---------- */
function ask(title, html, yes = 'Confirmer'){
  return new Promise(res => {
    setText('modalTitle', title); document.getElementById('modalBody').innerHTML = html; setText('modalYes', yes);
    const m = document.getElementById('modal'), back = document.activeElement;
    // Tout ce qui n'est pas la fenêtre (appli, barre globale, launcher…) devient inactif pendant la question
    let top = m; while (top.parentElement && top.parentElement !== document.body) top = top.parentElement;
    const figes = [...document.body.children].filter(x => x !== top && !x.inert && !/^(SCRIPT|STYLE|TEMPLATE)$/.test(x.tagName));
    m.classList.remove('hidden'); figes.forEach(x => { x.inert = true; });
    const no = document.getElementById('modalNo'), yesB = document.getElementById('modalYes');
    const key = e => { if (e.key === 'Escape') { e.preventDefault(); done(false); }
      else if (e.key === 'Tab') { e.preventDefault(); const f = [...m.querySelectorAll('input,select,textarea,button')].filter(x => !x.disabled);
        const i = f.indexOf(document.activeElement); f[(i + (e.shiftKey ? -1 : 1) + f.length) % f.length].focus(); }
      else if (e.key === 'Enter' && e.target.tagName === 'INPUT') { e.preventDefault(); done(true); } };
    const done = v => { m.classList.add('hidden'); figes.forEach(x => { x.inert = false; }); document.removeEventListener('keydown', key, true); setTimeout(() => { if (back && back.focus) back.focus(); }, 0); res(v); };
    document.addEventListener('keydown', key, true);
    yesB.onclick = () => done(true); no.onclick = () => done(false);
    const first = m.querySelector('#modalBody input'); if (first) { first.focus(); first.select(); } else no.focus();
  });
}
/* ---------- État vide : un seul composant (U5) ----------
   etatVide(phrase, { titre, action: { texte, id }, compact }) → HTML d'un bloc .empty (role="status").
   compact : dans une carte ou une liste, sans grand cadre. Une seule phrase par espace vide. */
/* Chiffre clé : un seul composant (U4). `valeur` est du HTML déjà échappé par l'appelant. */
function kpi(libelle, valeur){ return `<div class="stat"><span class="muted">${libelle}</span><b>${valeur}</b></div>`; }
const HORS_APPLI = 'Disponible dans l’appli installée.';
function etatVide(phrase, o = {}){
  const e = v => String(v == null ? '' : v).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  return `<div class="empty${o.compact ? ' compact' : ''}" role="status">${o.titre ? `<b class="empty-titre">${e(o.titre)}</b>` : ''}<span>${e(phrase)}</span>${o.action ? `<button type="button" class="btn" id="${e(o.action.id)}">${e(o.action.texte)}</button>` : ''}</div>`;
}
const escM = x => String(x).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
/* =================== DONNÉES RÉELLES (plugin) =================== */
const HAS_APP = !!window.tel;
const km = n => (n == null ? '–' : (n < 10 ? n.toFixed(1).replace('.', ',') : fmt(Math.round(n))) + ' km');
function dur(min){ if (min == null || min < 0) return '–'; const h = Math.floor(min/60), m = Math.round(min%60); return h ? `${h} h ${String(m).padStart(2,'0')}` : `${m} min`; }
function setText(id, v){ const el = document.getElementById(id); if (el && el.textContent !== String(v)) el.textContent = v; }
const esc = v => String(v == null ? '' : v).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

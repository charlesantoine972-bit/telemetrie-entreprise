/* Bord du menu latéral : calcul de la largeur pendant le glissement (fonction pure, testée dans tools/verify.test.js).
   - Le bord suit la souris en continu entre NAV_MIN et NAV_MAX (aucune zone morte, aucun saut).
   - Sous NAV_MIN, le menu se replie tout de suite en icônes, pendant le glissement (plus de bord bloqué à NAV_MIN
     jusqu'au relâchement : demande de Charles, 3 décembre).
   - Menu réduit : il ne se redéplie qu'au-delà de NAV_MIN + marge (hystérésis : pas de clignotement). */
const NAV_HYST = 24;
function largeurMenu(x, reduit, o){
  const min = o.min, max = o.max, hyst = o.hyst == null ? NAV_HYST : o.hyst;
  const borne = v => Math.round(Math.min(max, Math.max(min, v)));
  if (reduit) return x >= min + hyst ? { etat: 'large', largeur: borne(x) } : { etat: 'reduit', largeur: null };
  if (x < min) return { etat: 'reduit', largeur: null };
  return { etat: 'large', largeur: borne(x) };
}
// Au relâchement : « replier » devient le menu réduit, le reste ne change pas.
function finGlissement(etat){ return etat === 'replier' || etat === 'reduit' ? 'reduit' : 'large'; }
if (typeof module !== 'undefined' && module.exports) module.exports = { largeurMenu, finGlissement, NAV_HYST };

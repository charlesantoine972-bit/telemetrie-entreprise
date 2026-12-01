//! Branchement des paramètres « locaux » (tch-parametres-locaux) : état partagé, travaux d'arrière-plan
//! (copies automatiques de tes données, ménage des journaux), raccourcis en jeu, alerte du HUD,
//! application d'un import ou d'une copie. Aucun chemin ne vient de l'interface.
use crate::noyau::{verrou, Noyau};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tch_parametres_locaux::{copies, echange, journal, Journal, Preferences};

pub struct Locaux {
    pub dossier: PathBuf,
    pub prefs: Mutex<Preferences>,
    pub journal: Journal,
    /// Fichier choisi par « Importer… », en attente de la confirmation du joueur.
    pub import: Mutex<Option<Value>>,
    /// Alerte affichée dans le bandeau du HUD, jusqu'à l'instant donné.
    alerte: Mutex<Option<(Value, Instant)>>,
    /// Raccourcis en jeu enregistrés : identifiant du raccourci → action envoyée à la fenêtre.
    raccourcis: Mutex<Vec<(u32, &'static str)>>,
}

impl Locaux {
    pub fn creer(dossier: &std::path::Path) -> Self {
        Locaux { dossier: dossier.to_path_buf(), prefs: Mutex::new(Preferences::charger(dossier)), journal: Journal::new(dossier),
            import: Mutex::new(None), alerte: Mutex::new(None), raccourcis: Mutex::new(Vec::new()) }
    }
    pub fn prefs(&self) -> Value { verrou(&self.prefs).valeurs().clone() }
    pub fn oui(&self, cle: &str) -> bool { verrou(&self.prefs).oui(cle) }
}

/// Écrit dans le journal si « Enregistrer un journal » est actif et que le niveau est retenu.
pub fn journaliser(app: &AppHandle, niveau: &str, texte: &str) {
    let l = app.state::<Locaux>();
    let (actif, reglage) = { let p = verrou(&l.prefs); (p.oui("journal"), p.texte("journalNiveau")) };
    if actif && journal::retenu(niveau, &reglage) { l.journal.ecrire(niveau, texte); }
}

/// Préférence vraie / fausse (mises à jour…), lue par les autres branchements de la coquille.
pub fn oui(app: &AppHandle, cle: &str) -> bool { app.state::<Locaux>().oui(cle) }

/* ---------- Alerte dans le bandeau du HUD ---------- */

pub fn montrer_alerte(app: &AppHandle, titre: &str, texte: &str, duree: f64) -> bool {
    let visible = app.get_webview_window("hud").is_some_and(|f| f.is_visible().unwrap_or(false));
    if !visible { return false; }
    let (a, s) = tch_hud::alerte(titre, texte, duree);
    *verrou(&app.state::<Locaux>().alerte) = Some((a, Instant::now() + Duration::from_secs(s)));
    true
}

/// Alerte en cours (lue par la boucle du HUD toutes les 200 ms).
pub fn alerte_active(app: &AppHandle) -> Option<Value> {
    let l = app.state::<Locaux>();
    let mut a = verrou(&l.alerte);
    match &*a { Some((v, fin)) if Instant::now() < *fin => Some(v.clone()), Some(_) => { *a = None; None } None => None }
}

/* ---------- Raccourcis en jeu (tauri-plugin-global-shortcut) ---------- */

fn raccourci(v: &Value) -> Option<Shortcut> {
    if !tch_parametres_locaux::preferences::touche_valide(v) { return None; }
    let code: Code = v["code"].as_str()?.parse().ok()?;
    let mut m = Modifiers::empty();
    if v["ctrl"] == true { m |= Modifiers::CONTROL; }
    if v["alt"] == true { m |= Modifiers::ALT; }
    if v["shift"] == true { m |= Modifiers::SHIFT; }
    Some(Shortcut::new(Some(m), code))
}

/// Retire puis enregistre les raccourcis en jeu selon les préférences. Erreur si le système refuse une touche.
pub fn appliquer_raccourcis(app: &AppHandle) -> Result<(), String> {
    let l = app.state::<Locaux>();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    verrou(&l.raccourcis).clear();
    let p = l.prefs();
    if p["raccourcisJeu"] != true { return Ok(()); }
    let mut erreurs = Vec::new();
    for (cle, action) in [("toucheHud", "hud"), ("toucheBandeau", "bandeau")] {
        let Some(s) = raccourci(&p[cle]) else { continue };
        match gs.register(s) {
            Ok(()) => verrou(&l.raccourcis).push((s.id(), action)),
            Err(_) => erreurs.push(if action == "hud" { "Afficher / masquer le HUD" } else { "Bandeau suivant" }),
        }
    }
    if erreurs.is_empty() { Ok(()) } else {
        Err(format!("Touche déjà prise par un autre programme : {}. Choisis-en une autre.", erreurs.join(", ")))
    }
}

/// Plugin des raccourcis : une touche enregistrée envoie son action (« hud » ou « bandeau ») à la fenêtre principale.
pub fn plugin_raccourcis() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, s, e| {
            if e.state != ShortcutState::Pressed { return; }
            let action = verrou(&app.state::<Locaux>().raccourcis).iter().find(|(id, _)| *id == s.id()).map(|(_, a)| *a);
            if let Some(a) = action {
                journaliser(app, "detail", &format!("Raccourci en jeu : {a}"));
                let _ = app.emit_to("principale", "raccourci-jeu", a);
            }
        })
        .build()
}

/* ---------- Copies de tes données ---------- */

fn version(app: &AppHandle) -> String { tch_mises_a_jour::version_affichee(&app.package_info().version.to_string()) }

/// Contenu actuel au format d'échange (réglages + historique, et l'interface si elle est donnée).
pub fn contenu_actuel(app: &AppHandle, reglages: bool, historique: bool, interface: Option<&Value>) -> Value {
    let n = app.state::<Noyau>();
    let r = reglages.then(|| n.reglages());
    let h = historique.then(|| n.telemetrie.donnees());
    let date = tch_parametres_locaux::horodatage(tch_parametres_locaux::maintenant_ms());
    echange::construire(&version(app), &date, r.as_ref(), h.as_ref(), interface)
}

/// Copie automatique si elle est due, puis rotation. Renvoie le nom de la copie faite.
pub fn copie_auto(app: &AppHandle) -> Option<String> {
    let l = app.state::<Locaux>();
    let (frequence, garder) = { let p = verrou(&l.prefs); (p.texte("sauvegardeAuto"), p.nombre("sauvegardeGarder")) };
    if !copies::due(&l.dossier, &frequence, tch_parametres_locaux::maintenant_ms()) { return None; }
    let r = copies::creer(&l.dossier, copies::AUTO, &contenu_actuel(app, true, true, None), tch_parametres_locaux::maintenant_ms());
    copies::limiter(&l.dossier, garder.max(1) as usize);
    match r {
        Ok(nom) => { journaliser(app, "info", &format!("Copie automatique de tes données : {nom}")); Some(nom) }
        Err(e) => { journaliser(app, "erreur", &format!("Copie automatique impossible : {e}")); None }
    }
}

/// Remplace tes données par un export ou une copie, après avoir copié l'existant (`avant`).
/// Les réglages passent un par un par les vérifications habituelles : une valeur refusée est ignorée.
pub fn appliquer(app: &AppHandle, v: &Value, avant: &str, interface_actuelle: Option<&Value>) -> Result<Value, String> {
    echange::resume(v)?;
    let l = app.state::<Locaux>();
    let n = app.state::<Noyau>();
    copies::creer(&l.dossier, avant, &contenu_actuel(app, true, true, interface_actuelle), tch_parametres_locaux::maintenant_ms())
        .map_err(|e| format!("Rien n’a été remplacé : la copie de tes données actuelles a échoué ({e})."))?;
    copies::limiter(&l.dossier, verrou(&l.prefs).nombre("sauvegardeGarder").max(1) as usize);
    let mut ignores: Vec<String> = Vec::new();
    if let Some(r) = v.get("reglages").filter(|r| r.is_object()) {
        let actif_avant = n.reglages()["activeGame"].as_str().unwrap_or("ets2").to_string();
        let (modifs, _) = echange::decouper_reglages(r);
        for (jeu, m) in modifs {
            if let Some(g) = &jeu { if let Ok(e) = verrou(&n.reglages).set_game(g) { n.apres(&e); } }
            for (k, x) in m {
                let mut une = serde_json::Map::new();
                une.insert(k.clone(), x);
                match verrou(&n.reglages).set_settings(&Value::Object(une)) {
                    Ok(e) => n.apres(&e),
                    Err(_) => ignores.push(k),
                }
            }
        }
        if let Ok(e) = verrou(&n.reglages).set_game(&actif_avant) { n.apres(&e); }
        let _ = app.emit_to("principale", "settings-changed", n.reglages());
    }
    if let Some(h) = v.get("historique") { n.telemetrie.remplacer_donnees(h)?; }
    ignores.sort(); ignores.dedup();
    journaliser(app, "info", &format!("Données reprises ({avant}). Réglages ignorés : {}", if ignores.is_empty() { "aucun".into() } else { ignores.join(", ") }));
    Ok(json!({ "interface": v.get("interface").and_then(|i| echange::interface_propre(i).ok()), "ignores": ignores }))
}

/// Au démarrage : raccourcis, puis toutes les 10 min copie automatique et ménage des journaux.
pub fn demarrer(app: &AppHandle) {
    journaliser(app, "info", &format!("Démarrage de Truck & Coach Hub {}", version(app)));
    if let Err(e) = appliquer_raccourcis(app) { journaliser(app, "erreur", &e); }
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        loop {
            copie_auto(&a);
            let l = a.state::<Locaux>();
            let jours = verrou(&l.prefs).nombre("journalJours").max(1);
            l.journal.menage(jours);
            std::thread::sleep(Duration::from_secs(10 * 60));
        }
    });
}

//! Paramètres « locaux » (`window.tel.locaux.*`, propres à Diamond) : notifications, alerte du HUD,
//! préférences lues par le cœur, stockage, nettoyage, export / import, copies, journal, diagnostic.
//! Les dossiers sont fixés côté Rust ; les fichiers choisis par le joueur passent par la boîte de
//! dialogue du système. Réponses `{ok, data}` (ou `{ok, error}`), jamais d'exception.
use crate::locaux::{self, Locaux};
use crate::noyau::{bloquant, ok_data, texte, verrou, Noyau};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tch_parametres_locaux::{copies, diagnostic, echange, stockage};

type Rep = Result<Value, String>;

fn date() -> String { tch_parametres_locaux::horodatage(tch_parametres_locaux::maintenant_ms())[..10].to_string() }

/// `locaux.preferences()`
#[tauri::command]
pub fn locaux_preferences(l: State<Locaux>) -> Value { l.prefs() }

/// `locaux.setPreferences(patch)` : vérifiées, enregistrées ; les raccourcis en jeu suivent.
#[tauri::command]
pub fn locaux_preferences_ecrire(app: AppHandle, l: State<Locaux>, patch: Value) -> Value {
    let r = verrou(&l.prefs).modifier(&patch);
    let Ok(prefs) = r else { return ok_data(r) };
    let touches = ["raccourcisJeu", "toucheHud", "toucheBandeau"].iter().any(|k| patch.get(*k).is_some());
    let avertissement = if touches { locaux::appliquer_raccourcis(&app).err() } else { None };
    json!({ "ok": true, "data": prefs, "avertissement": avertissement })
}

/// `locaux.notifier(titre, texte)` : notification du système.
#[tauri::command]
pub fn locaux_notifier(app: AppHandle, titre: Value, corps: Value) -> Value {
    let (t, b) = (tch_parametres_locaux::texte_sur(&texte(&titre), 80), tch_parametres_locaux::texte_sur(&texte(&corps), 240));
    if t.is_empty() { return json!({ "ok": false, "error": "Notification vide." }); }
    locaux::journaliser(&app, "detail", &format!("Notification : {t} — {b}"));
    ok_data(app.notification().builder().title(t).body(b).show().map(|_| json!(true))
        .map_err(|_| "Le système a refusé la notification. Vérifie les notifications de Windows pour l’appli.".into()))
}

/// `locaux.alerteHud(titre, texte, duree)` : vrai si l'alerte est montrée dans le bandeau (HUD visible).
#[tauri::command]
pub fn locaux_alerte_hud(app: AppHandle, titre: Value, corps: Value, duree: Value) -> bool {
    locaux::montrer_alerte(&app, &texte(&titre), &texte(&corps), duree.as_f64().unwrap_or(10.0))
}

/// `locaux.stockage()` : place prise dans le dossier de données, par rubrique.
#[tauri::command]
pub async fn locaux_stockage(app: AppHandle) -> Rep {
    bloquant(&app, |n| ok_data(Ok(stockage::inventaire(&n.dossier)))).await
}

/// `locaux.nettoyer()` : fichiers temporaires de plus d'une heure (jamais réglages, historique ni copies).
#[tauri::command]
pub async fn locaux_nettoyer(app: AppHandle) -> Rep {
    let a = app.clone();
    bloquant(&app, move |n| {
        let r = stockage::nettoyer(&n.dossier, &std::env::temp_dir(), std::time::Duration::from_secs(3600), std::time::SystemTime::now());
        locaux::journaliser(&a, "info", &format!("Nettoyage : {} fichier(s) temporaire(s) supprimé(s)", r["fichiers"]));
        ok_data(Ok(r))
    }).await
}

/// `locaux.ouvrirDossier(quoi)` : « donnees », « journaux » ou « copies » (dossiers fixes, créés si besoin).
#[tauri::command]
pub fn locaux_ouvrir_dossier(app: AppHandle, n: State<Noyau>, quoi: Value) -> Value {
    let d = match texte(&quoi).as_str() {
        "donnees" => n.dossier.clone(),
        "journaux" => n.dossier.join(tch_parametres_locaux::DOSSIER_JOURNAUX),
        "copies" => copies::dossier(&n.dossier),
        _ => return json!({ "ok": false, "error": "Dossier inconnu." }),
    };
    let _ = std::fs::create_dir_all(&d);
    ok_data(app.opener().open_path(d.to_string_lossy(), None::<&str>).map(|_| json!(true)).map_err(|e| format!("Dossier impossible à ouvrir : {e}")))
}

/// `locaux.exporter(quoi, interface)` : quoi = « tout », « reglages » ou « historique » ; fichier choisi par le joueur.
#[tauri::command]
pub async fn locaux_exporter(app: AppHandle, quoi: Value, interface: Value) -> Rep {
    let q = texte(&quoi);
    let (r, h) = match q.as_str() { "reglages" => (true, false), "historique" => (false, true), _ => (true, true) };
    let a = app.clone();
    bloquant(&app, move |_| {
        let contenu = locaux::contenu_actuel(&a, r, h, if r { Some(&interface) } else { None });
        let Some(f) = a.dialog().file().set_title("Exporter tes données").add_filter("Données Truck & Coach Hub", &["json"])
            .set_file_name(format!("truck-coach-hub-donnees-{}.json", date())).blocking_save_file() else { return ok_data(Ok(json!(null))) };
        let Ok(p) = f.into_path() else { return ok_data(Err("Ce dossier ne peut pas être utilisé.".into())) };
        let texte = serde_json::to_string(&contenu).unwrap_or_default();
        let r = tch_parametres::stockage::ecrire_atomique(&p, &texte).map_err(|e| format!("Export impossible : {e}."));
        locaux::journaliser(&a, if r.is_ok() { "info" } else { "erreur" }, &format!("Export de tes données ({q}) : {}", if r.is_ok() { "fait" } else { "échec" }));
        ok_data(r.map(|_| json!({ "fichier": p.file_name().map(|x| x.to_string_lossy().into_owned()) })))
    }).await
}

/// `locaux.importer()` : choix du fichier, lecture et résumé. Rien ne change avant `importerConfirmer`.
#[tauri::command]
pub async fn locaux_importer(app: AppHandle) -> Rep {
    let a = app.clone();
    bloquant(&app, move |_| {
        let l = a.state::<Locaux>();
        *verrou(&l.import) = None;
        let Some(f) = a.dialog().file().set_title("Importer des données").add_filter("Données Truck & Coach Hub", &["json"])
            .blocking_pick_file() else { return ok_data(Ok(json!(null))) };
        let Ok(p) = f.into_path() else { return ok_data(Err("Ce fichier ne peut pas être lu.".into())) };
        if std::fs::metadata(&p).map_or(true, |m| m.len() > echange::TAILLE_MAX) { return ok_data(Err("Fichier trop gros ou illisible.".into())); }
        let v: Value = match std::fs::read(&p).ok().and_then(|o| serde_json::from_slice(&o).ok()) {
            Some(v) => v, None => return ok_data(Err("Ce fichier n’est pas un export de Truck & Coach Hub.".into())),
        };
        let r = echange::resume(&v);
        if r.is_ok() { *verrou(&l.import) = Some(v); }
        ok_data(r)
    }).await
}

/// `locaux.importerConfirmer(interface)` : copie de l'existant (avec l'interface actuelle), puis reprise.
#[tauri::command]
pub async fn locaux_importer_confirmer(app: AppHandle, interface: Value) -> Rep {
    let a = app.clone();
    bloquant(&app, move |_| {
        let Some(v) = verrou(&a.state::<Locaux>().import).take() else { return ok_data(Err("Choisis d’abord un fichier.".into())) };
        ok_data(locaux::appliquer(&a, &v, copies::AVANT_IMPORT, Some(&interface)))
    }).await
}

/// `locaux.copies()` : copies de tes données, de la plus récente à la plus ancienne.
#[tauri::command]
pub fn locaux_copies(n: State<Noyau>) -> Value { ok_data(Ok(Value::Array(copies::lister(&n.dossier)))) }

/// `locaux.restaurer(nom, interface)` : reprend une copie (nom vérifié), après une copie de l'existant.
#[tauri::command]
pub async fn locaux_copie_restaurer(app: AppHandle, nom: Value, interface: Value) -> Rep {
    let (a, nom) = (app.clone(), texte(&nom));
    bloquant(&app, move |n| ok_data(copies::lire(&n.dossier, &nom).and_then(|v| locaux::appliquer(&a, &v, copies::AVANT_RESTAURATION, Some(&interface))))).await
}

/// `locaux.journal(niveau, texte)` : une ligne de l'interface dans le journal (si le niveau est retenu).
#[tauri::command]
pub fn locaux_journal(app: AppHandle, niveau: Value, corps: Value) -> bool {
    locaux::journaliser(&app, &texte(&niveau), &format!("[interface] {}", texte(&corps)));
    true
}

/// `locaux.diagnostic(avecReglages, interface)` : rapport texte enregistré où le joueur le choisit.
#[tauri::command]
pub async fn locaux_diagnostic(app: AppHandle, avec_reglages: Value, interface: Value) -> Rep {
    let (a, avec) = (app.clone(), crate::commandes::vrai(&avec_reglages));
    bloquant(&app, move |n| {
        let s = n.telemetrie.snapshot(&n.reglages());
        let plugin: Vec<String> = verrou(&n.plugin).as_array().cloned().unwrap_or_default().iter()
            .map(|g| format!("{} : {} ({})", g["name"].as_str().unwrap_or("?"), g["status"].as_str().unwrap_or("?"), g["message"].as_str().unwrap_or(""))).collect();
        let maj = a.state::<tch_mises_a_jour::MisesAJour>().etat();
        let infos = [
            ("Appli", format!("Truck & Coach Hub {}", tch_mises_a_jour::version_affichee(&a.package_info().version.to_string()))),
            ("Système", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
            ("Date du rapport", tch_parametres_locaux::horodatage(tch_parametres_locaux::maintenant_ms())),
            ("Plugin du jeu", if plugin.is_empty() { "aucun jeu trouvé".into() } else { plugin.join(" · ") }),
            ("Jeu connecté", if s["connected"] == true { format!("oui ({})", s["live"]["game"].as_str().unwrap_or("?")) } else { "non".into() }),
            ("Dernier message du plugin", n.telemetrie.dernier_paquet().map_or("jamais".into(), |d| format!("il y a {} s", d.as_secs()))),
            ("Erreur d’écoute", s["socketError"].as_str().unwrap_or("aucune").to_string()),
            ("Historique", n.telemetrie.historique()["etat"].as_str().unwrap_or("?").to_string()),
            ("Mises à jour", maj["state"].as_str().unwrap_or("?").to_string()),
        ];
        let lignes = a.state::<Locaux>().journal.dernieres_lignes(200);
        let reglages = avec.then(|| n.reglages());
        let iface = if avec { echange::interface_propre(&interface).ok() } else { None };
        let mut t = diagnostic::rapport(&infos, reglages.as_ref(), iface.as_ref(), &lignes);
        // Le nom de la session Windows (dans les chemins) n'apparaît pas non plus.
        if let Ok(h) = a.path().home_dir() { let h = h.to_string_lossy().into_owned(); if h.len() > 3 { t = t.replace(&h, "~"); } }
        let Some(f) = a.dialog().file().set_title("Enregistrer le rapport de diagnostic").add_filter("Texte", &["txt"])
            .set_file_name(format!("diagnostic-truck-coach-hub-{}.txt", date())).blocking_save_file() else { return ok_data(Ok(json!(null))) };
        let Ok(p) = f.into_path() else { return ok_data(Err("Ce dossier ne peut pas être utilisé.".into())) };
        let r = tch_parametres::stockage::ecrire_atomique(&p, &t).map_err(|e| format!("Rapport impossible à enregistrer : {e}."));
        locaux::journaliser(&a, "info", "Rapport de diagnostic créé");
        ok_data(r.map(|_| json!({ "fichier": p.file_name().map(|x| x.to_string_lossy().into_owned()) })))
    }).await
}

/// `locaux.exporterTableau(contenu)` : enregistre les changements du tableau de bord (JSON fait par l'interface)
/// dans un fichier choisi par Charles (boîte « Enregistrer sous »). Le contenu est vérifié : JSON, 1 Mo au plus.
#[tauri::command]
pub async fn locaux_exporter_tableau(app: AppHandle, contenu: Value) -> Rep {
    let a = app.clone();
    bloquant(&app, move |_| {
        let texte = match &contenu { Value::String(s) => s.clone(), v => serde_json::to_string_pretty(v).unwrap_or_default() };
        if texte.len() > 1_000_000 || serde_json::from_str::<Value>(&texte).is_err() { return ok_data(Err("Changements illisibles : rien n'a été enregistré.".into())); }
        let Some(f) = a.dialog().file().set_title("Exporter mes changements du tableau de bord").add_filter("Changements du tableau de bord", &["json"])
            .set_file_name(format!("tableau-modifs-{}.json", date())).blocking_save_file() else { return ok_data(Ok(json!(null))) };
        let Ok(p) = f.into_path() else { return ok_data(Err("Ce dossier ne peut pas être utilisé.".into())) };
        let r = tch_parametres::stockage::ecrire_atomique(&p, &texte).map_err(|e| format!("Export impossible : {e}."));
        ok_data(r.map(|_| json!({ "fichier": p.file_name().map(|x| x.to_string_lossy().into_owned()) })))
    }).await
}

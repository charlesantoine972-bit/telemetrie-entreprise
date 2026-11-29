//! Travaux d'arrière-plan, comme les setInterval de main.js : HUD (200 ms), événements de la
//! télémétrie, jeu détecté (2 s), couleur de Windows (5 s), Discord (10 s, fil à part car il peut attendre).
use crate::noyau::{verrou, Noyau};
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tch_telemetrie::Evenement;

const PRINCIPALE: &str = "principale";

pub fn demarrer(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        let mut accent = tch_parametres::systeme::accent();
        for tour in 0u64.. {
            std::thread::sleep(Duration::from_millis(200));
            crate::hud::tic(&a);
            vehicules(&a);
            if tour % 10 == 0 { jeu_detecte(&a); }
            if tour % 25 == 0 {
                let maintenant = tch_parametres::systeme::accent();
                if maintenant != accent {
                    accent = maintenant;
                    let _ = a.emit_to(PRINCIPALE, "system-accent", json!(accent));
                }
            }
        }
    });
    let a = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        let n = a.state::<Noyau>();
        if let Err(e) = n.discord.update(&n.telemetrie.snapshot(&n.reglages())) { eprintln!("Discord Rich Presence : {e}"); }
    });
}

/// Car vu en service (ou car qui tire une remorque) : la liste `coachVehicles` des réglages suit.
fn vehicules(app: &AppHandle) {
    let n = app.state::<Noyau>();
    for e in n.telemetrie.prendre_evenements() {
        let change = match &e {
            Evenement::Car(id) => verrou(&n.reglages).noter_vehicule_car(id, true),
            Evenement::PasCar(id) => verrou(&n.reglages).noter_vehicule_car(id, false),
            _ => false,
        };
        if change { n.telemetrie.definir_reglages(&n.reglages()); }
    }
}

/// Le jeu lancé décide des réglages chargés (ETS2 ou ATS) ; l'interface est prévenue.
fn jeu_detecte(app: &AppHandle) {
    let n = app.state::<Noyau>();
    let s = n.telemetrie.snapshot(&n.reglages());
    let Some(jeu) = s["live"]["game"].as_str().filter(|_| s["connected"] == true) else { return };
    let jeu = if jeu == "ats" { "ats" } else { "ets2" };
    if verrou(&n.reglages).changer_jeu_detecte(jeu) {
        let r = n.reglages();
        n.telemetrie.definir_reglages(&r);
        let _ = app.emit_to(PRINCIPALE, "settings-changed", r);
    }
}

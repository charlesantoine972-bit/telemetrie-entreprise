//! Fenêtre du HUD par-dessus le jeu (syncHud de main.js) : sans cadre, transparente, toujours devant,
//! hors barre des tâches, jamais focalisée, traversée par la souris. Elle n'a AUCUNE commande
//! (capabilities/hud.json : seulement l'écoute de l'événement « hud »), ce qui corrige S3.
use crate::noyau::Noyau;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const ETIQUETTE: &str = "hud";
/// Dernière place donnée à la fenêtre (pour ne la déplacer que quand elle change).
static PLACE: std::sync::Mutex<Option<(f64, f64, f64, f64)>> = std::sync::Mutex::new(None);

fn bornes(app: &AppHandle, n: &Noyau, vehicule: &str) -> (f64, f64, f64, f64) {
    let ecran = app.primary_monitor().ok().flatten().map(|m| {
        let f = m.scale_factor();
        let (p, t) = (m.position(), m.size());
        (p.x as f64 / f, p.y as f64 / f, t.width as f64 / f, t.height as f64 / f)
    });
    tch_hud::bornes(ecran.unwrap_or((0.0, 0.0, 1920.0, 1080.0)), &n.reglages(), vehicule)
}

fn creer(app: &AppHandle, (x, y, w, h): (f64, f64, f64, f64)) -> tauri::Result<WebviewWindow> {
    let f = WebviewWindowBuilder::new(app, ETIQUETTE, WebviewUrl::App("hud.html".into()))
        .title("Truck & Coach Hub Diamond — HUD")
        .position(x, y).inner_size(w, h)
        .decorations(false).transparent(true).shadow(false).resizable(false)
        .always_on_top(true).skip_taskbar(true).focused(false).focusable(false).visible(false)
        .initialization_script(crate::PONT)
        .on_navigation(crate::page_interne)
        .build()?;
    Ok(f)
}

/// Appelé toutes les 200 ms : crée / détruit la fenêtre, la place, lui envoie les données.
pub fn tic(app: &AppHandle) {
    let n = app.state::<Noyau>();
    let reglages = n.reglages();
    let test = n.test_hud_en_cours();
    let voulu = reglages["modules"]["hud"] == true || test;
    let fenetre = app.get_webview_window(ETIQUETTE);
    if !voulu {
        if let Some(f) = fenetre { let _ = f.destroy(); }
        return;
    }
    let mut instantane = n.telemetrie.snapshot(&reglages);
    if test { tch_hud::demonstration(&mut instantane, secondes()); }
    let vehicule = instantane["vehicleType"].as_str().unwrap_or("camion").to_string();
    let b = bornes(app, &n, &vehicule);
    let f = match fenetre {
        Some(f) if *crate::noyau::verrou(&PLACE) == Some(b) => f,
        Some(f) => {
            *crate::noyau::verrou(&PLACE) = Some(b);
            let _ = f.set_position(LogicalPosition::new(b.0, b.1));
            let _ = f.set_size(LogicalSize::new(b.2, b.3));
            f
        }
        None => match creer(app, b) { Ok(f) => { *crate::noyau::verrou(&PLACE) = Some(b); f } Err(e) => { eprintln!("HUD : {e}"); return; } },
    };
    let mut d = tch_hud::donnees(&instantane, &reglages, n.telemetrie.frais(), test);
    // Alerte des Paramètres → Notifications (« Afficher les alertes dans le bandeau »), le temps choisi.
    if let Some(a) = crate::locaux::alerte_active(app) { d["alerte"] = a; }
    if d["show"] == true {
        if !f.is_visible().unwrap_or(false) {
            let _ = f.show();
            // Après l'affichage : sous Linux, la fenêtre doit exister à l'écran pour ignorer la souris.
            let _ = f.set_ignore_cursor_events(true);
        }
        let _ = app.emit_to(ETIQUETTE, "hud", d);
    } else if f.is_visible().unwrap_or(false) {
        let _ = f.hide();
    }
}

fn secondes() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

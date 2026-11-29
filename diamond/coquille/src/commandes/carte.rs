//! Carte : ancienne carte (`map.*`, tuiles `tchmap://`) et TCH Map (`tchMap.*`, programme GPL séparé
//! lancé avec Node). Toute la logique est dans tch-carte ; ici, seulement le branchement.
use crate::noyau::{bloquant, texte, verrou, Noyau};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tch_carte::{CarteJeu, ServeurCarte, Tuiles};

type Rep = Result<Value, String>;

/// Chemins des programmes annexes : ressources de l'installateur, ou dossiers du dépôt en développement.
pub struct Annexes { pub node: PathBuf, pub tch_map: PathBuf, pub tch_mods: PathBuf, pub relais: PathBuf, pub villes: PathBuf }

impl Annexes {
    pub fn trouver(app: &AppHandle) -> Self {
        let res = app.path().resource_dir().ok();
        let depot = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        // Sous Windows, Tauri donne des chemins « \\?\C:\… » que Node ne sait pas toujours suivre
        // (chargement des modules de la carte) : on les remet sous la forme habituelle « C:\… ».
        let choisir = |installe: &str, dev: PathBuf| -> PathBuf {
            let p = res.as_ref().map(|r| r.join(installe)).filter(|p| p.exists()).unwrap_or(dev);
            dunce::simplified(&p).to_path_buf()
        };
        // Node fourni à côté du programme (programme annexe Tauri), sinon celui du PATH (développement).
        let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
        let nom = if cfg!(windows) { "node.exe" } else { "node" };
        let node = exe.map(|d| d.join(nom)).filter(|p| p.is_file()).map(|p| dunce::simplified(&p).to_path_buf()).unwrap_or_else(|| PathBuf::from(nom));
        Annexes {
            node,
            tch_map: choisir("tch-map", depot.join("tch-map")),
            tch_mods: choisir("tch-mods", depot.join("tch-mods")),
            relais: choisir("gpl/relais.cjs", depot.join("diamond/gpl/relais.cjs")),
            villes: choisir("data/villes.js", depot.join("app/data/villes.js")),
        }
    }
}

pub struct EtatCarte {
    pub annexes: Annexes,
    pub tuiles: Tuiles,
    pub carte_jeu: CarteJeu,
    pub serveur: Arc<ServeurCarte>,
    /// Envoi en direct vers la carte affichée : drapeau d'arrêt de la boucle en cours.
    direct: Mutex<Option<Arc<AtomicBool>>>,
    jeu_affiche: Mutex<String>,
}

impl EtatCarte {
    pub fn creer(app: &AppHandle, n: &Noyau) -> Self {
        let annexes = Annexes::trouver(app);
        let tuiles = Tuiles::new(n.dossier.join("Carte (cache)"));
        tuiles.charger(&n.reglages()["mapTilesets"]);
        let donnees = dunce::simplified(&n.dossier.join("TCH Map")).to_path_buf();
        let carte_jeu = CarteJeu::new(donnees.clone(), annexes.tch_map.clone(), annexes.node.clone());
        let serveur = Arc::new(ServeurCarte::new(annexes.tch_map.clone(), annexes.relais.clone(), annexes.node.clone(), donnees));
        let (s, a) = (serveur.clone(), app.clone());
        carte_jeu.quand_fini(move |game, rev| {
            s.envoyer(&json!({ "type": "donnees", "game": game, "rev": rev }));
            let a = a.clone();
            std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); preparer_auto(&a); });
        });
        EtatCarte { annexes, tuiles, carte_jeu, serveur, direct: Mutex::new(None), jeu_affiche: Mutex::new("ets2".into()) }
    }

    pub fn arreter(&self) {
        self.carte_jeu.annuler();
        self.serveur.arreter();
    }
}

fn dossier_du_jeu(n: &Noyau, game: &str) -> Option<PathBuf> {
    let chemins = verrou(&n.reglages).dossiers_de_jeu();
    tch_jeu::trouver_jeux(&chemins).into_iter().find(|j| j.id == game).map(|j| PathBuf::from(j.dir))
}

fn progression(app: &AppHandle) -> tch_carte::Progression {
    let a = app.clone();
    Arc::new(move |m: Value| { let _ = a.emit_to("principale", "tchmap-progression", m); })
}

/// Comme `carteJeu.auto()` : la carte du jeu se prépare seule si elle manque ou si le jeu / les DLC ont changé.
pub fn preparer_auto(app: &AppHandle) {
    let (n, c) = (app.state::<Noyau>(), app.state::<EtatCarte>());
    let r = n.reglages();
    if r["carteAuto"] == false || c.carte_jeu.en_cours() { return; }
    let actif = if r["activeGame"] == "ats" { "ats" } else { "ets2" };
    for g in [actif, if actif == "ats" { "ets2" } else { "ats" }] {
        let dir = dossier_du_jeu(&n, g);
        if c.carte_jeu.a_preparer(g, dir.as_deref()) {
            c.carte_jeu.lancer(g, dir.as_deref(), n.telemetrie.connecte(), true, progression(app));
            return;
        }
    }
}

/// Protocole `tchmap://<jeu>/<z>/<x>/<y>.png` (Windows : `http://tchmap.localhost/…`).
pub fn protocole(ctx: tauri::UriSchemeContext<'_, tauri::Wry>, req: tauri::http::Request<Vec<u8>>, rep: tauri::UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let adresse = req.uri().to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let r = app.state::<EtatCarte>().tuiles.tuile_depuis_adresse(&adresse);
        let reponse = match r {
            Ok((png, cache)) => tauri::http::Response::builder().header("content-type", "image/png").header("cache-control", cache).body(png),
            Err(statut) => tauri::http::Response::builder().status(statut).body(Vec::new()),
        };
        rep.respond(reponse.unwrap_or_default());
    });
}

#[tauri::command]
pub fn carte_info(c: tauri::State<EtatCarte>) -> Value { c.tuiles.info() }

#[tauri::command]
pub fn carte_historique(n: tauri::State<Noyau>) -> Value { n.telemetrie.map_history() }

/// `map.selectTileset(game)` : dossier exporté par TsMap, vérifié puis enregistré (ancien choix remis si échec).
#[tauri::command]
pub async fn carte_choisir(app: AppHandle, game: Value) -> Rep {
    let g = texte(&game);
    if !matches!(g.as_str(), "ets2" | "ats") { return Err("Jeu de carte inconnu.".into()); }
    let choix = app.dialog().file().set_title("Choisis le dossier exporté par TsMap (TileMapInfo.json et Tiles)").blocking_pick_folder();
    let Some(dir) = choix.and_then(|d| d.into_path().ok()) else { return Ok(json!({ "canceled": true })) };
    bloquant(&app.clone(), move |n| {
        let c = app.state::<EtatCarte>();
        let avant = n.reglages()["mapTilesets"][&g].as_str().map(String::from);
        let choisi = c.tuiles.choisir_dossier(&g, &dir)?;
        if let Err(e) = verrou(&n.reglages).regler_tuiles(&g, Some(&dir.to_string_lossy())) {
            let _ = match avant { Some(p) => c.tuiles.choisir_dossier(&g, Path::new(&p)).map(|_| ()), None => c.tuiles.oublier(&g) };
            return Err(e);
        }
        Ok(json!({ "canceled": false, "info": c.tuiles.info(), "selected": choisi }))
    }).await?
}

/// `map.useLegacy(game)` : retour aux tuiles téléchargées.
#[tauri::command]
pub fn carte_ancienne(n: tauri::State<Noyau>, c: tauri::State<EtatCarte>, game: Value) -> Rep {
    let g = texte(&game);
    if !matches!(g.as_str(), "ets2" | "ats") { return Err("Jeu de carte inconnu.".into()); }
    let avant = n.reglages()["mapTilesets"][&g].as_str().map(String::from);
    c.tuiles.oublier(&g)?;
    if let Err(e) = verrou(&n.reglages).regler_tuiles(&g, None) {
        if let Some(p) = avant { let _ = c.tuiles.choisir_dossier(&g, Path::new(&p)); }
        return Err(e);
    }
    Ok(c.tuiles.info())
}

#[tauri::command]
pub async fn carte_cache(app: AppHandle) -> Rep {
    bloquant(&app.clone(), move |_| app.state::<EtatCarte>().tuiles.cache_taille()).await
}

#[tauri::command]
pub async fn carte_vider_cache(app: AppHandle) -> Rep {
    bloquant(&app.clone(), move |_| app.state::<EtatCarte>().tuiles.vider_cache()).await?
}

/// `tchMap.start()` : lance (une fois) le serveur de carte et renvoie son adresse locale protégée.
#[tauri::command]
pub async fn tchmap_demarrer(app: AppHandle) -> Value {
    let r = bloquant(&app.clone(), move |_| {
        let c = app.state::<EtatCarte>();
        c.serveur.demarrer(tch_carte::lire_villes(&c.annexes.villes))
    }).await.and_then(|r| r);
    match r { Ok(url) => json!({ "ok": true, "url": url }), Err(e) => json!({ "ok": false, "error": e }) }
}

/// `tchMap.visible(on, opts)` : envoi en direct (état 250 ms, tracé 5 s) seulement quand la page Carte est affichée.
#[tauri::command]
pub fn tchmap_visible(app: AppHandle, c: tauri::State<EtatCarte>, on: Value, opts: Value) -> bool {
    if let Some(ancien) = verrou(&c.direct).take() { ancien.store(true, Ordering::Relaxed); }
    if !crate::commandes::vrai(&on) || c.serveur.adresse().is_none() { return true; }
    if let Some(g) = opts["game"].as_str() {
        let g = tch_carte::jeu(g).to_string();
        c.serveur.envoyer(&json!({ "type": "config", "game": g }));
        *verrou(&c.jeu_affiche) = g;
    }
    if let Some(f) = opts["follow"].as_bool() { c.serveur.envoyer(&json!({ "type": "config", "follow": f })); }
    let arret = Arc::new(AtomicBool::new(false));
    *verrou(&c.direct) = Some(arret.clone());
    std::thread::spawn(move || {
        let mut trace: Option<Instant> = None;
        while !arret.load(Ordering::Relaxed) {
            let (n, c) = (app.state::<Noyau>(), app.state::<EtatCarte>());
            let jeu = verrou(&c.jeu_affiche).clone();
            let etat = tch_carte::message_etat(&n.telemetrie.snapshot(&n.reglages()), &jeu);
            c.serveur.envoyer(&etat);
            if trace.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                trace = Some(Instant::now());
                let g = etat["game"].as_str().unwrap_or(&jeu).to_string();
                c.serveur.envoyer(&tch_carte::message_trace(&n.telemetrie.map_history(), &g));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
    true
}

#[tauri::command]
pub fn tchmap_theme(c: tauri::State<EtatCarte>, theme: Value) -> bool {
    c.serveur.envoyer(&tch_carte::message_theme(&theme));
    true
}

#[tauri::command]
pub async fn tchmap_statut(app: AppHandle, game: Value) -> Rep {
    let g = tch_carte::jeu(&texte(&game));
    bloquant(&app.clone(), move |n| {
        let dir = dossier_du_jeu(n, g);
        app.state::<EtatCarte>().carte_jeu.statut(g, dir.as_deref())
    }).await
}

#[tauri::command]
pub async fn tchmap_preparer(app: AppHandle, game: Value) -> Rep {
    let g = tch_carte::jeu(&texte(&game));
    bloquant(&app.clone(), move |n| {
        let dir = dossier_du_jeu(n, g);
        app.state::<EtatCarte>().carte_jeu.lancer(g, dir.as_deref(), n.telemetrie.connecte(), false, progression(&app))
    }).await
}

#[tauri::command]
pub fn tchmap_annuler(c: tauri::State<EtatCarte>) -> bool {
    c.carte_jeu.annuler();
    true
}

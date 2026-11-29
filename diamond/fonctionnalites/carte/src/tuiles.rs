//! Ancienne carte : réglages des tuiles TsMap (port de src/map.js et src/map-tileset.js).
//! Les tuiles viennent d'un dossier exporté par TsMap (choisi par le joueur dans une boîte de dialogue
//! de la coquille, jamais d'un chemin envoyé par la page), sinon de la collection libre « SCS_Map_Tiles »
//! (licence MIT), téléchargées à la demande puis gardées dans un cache sur le PC (voir tuiles_http.rs).
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Réglages fixes de chaque jeu : (jeu, dossier distant, x1, x2, y1, y2, version).
const CARTES: [(&str, &str, f64, f64, f64, f64, &str); 2] = [
    ("ets2", "ets2/latest", -94621.8047, 79370.13, -80209.1641, 93782.77, "1.49"),
    ("ats", "ats/latest", -127721.344, 20049.6563, -72181.5, 75589.5, "1.48"),
];

/// Dossier TsMap choisi pour un jeu.
#[derive(Clone)]
pub(crate) struct Jeu {
    pub racine: PathBuf,
    pub info: Map<String, Value>,
}

/// Tuiles de l'ancienne carte pour les deux jeux.
pub struct Tuiles {
    pub(crate) cache: PathBuf,
    pub(crate) choisis: Mutex<HashMap<&'static str, Jeu>>,
    /// Une seule requête à la fois par tuile (fichier du cache → verrou partagé).
    pub(crate) en_vol: Mutex<HashMap<PathBuf, Arc<Mutex<Option<std::time::Instant>>>>>,
    /// Adresse des tuiles téléchargées (fixe ; changée seulement dans les tests).
    pub(crate) source: String,
}

pub(crate) fn code(game: &str) -> Option<&'static str> {
    CARTES.iter().find(|c| c.0 == game).map(|c| c.0)
}

pub(crate) fn dossier_distant(game: &str) -> &'static str {
    CARTES.iter().find(|c| c.0 == game).map_or("ets2/latest", |c| c.1)
}

/// Réglages de base d'un jeu (forme de `MAPS[game]`).
fn base(c: &(&str, &str, f64, f64, f64, f64, &str)) -> Map<String, Value> {
    let v = json!({ "dir": c.1, "x1": c.2, "x2": c.3, "y1": c.4, "y2": c.5, "tileSize": 512, "minZoom": 0, "maxZoom": 8,
        "version": c.6, "localGenerated": false });
    match v { Value::Object(m) => m, _ => Map::new() }
}

/// `Number(v)` de JavaScript (null → 0, "" → 0, texte non numérique → NaN).
fn nombre(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => { let t = s.trim(); if t.is_empty() { 0.0 } else { t.parse().unwrap_or(f64::NAN) } }
        Some(_) => f64::NAN,
    }
}

fn vrai(v: &Value) -> bool { !matches!(v, Value::Null | Value::Bool(false)) && v != "" && v != 0 }

/// `readTileset` : vérifie un dossier exporté par TsMap (TileMapInfo.json + première tuile).
pub(crate) fn lire_dossier(dir: &Path) -> Result<Jeu, String> {
    let invalide = || "Le fichier TileMapInfo.json est invalide ou incomplet.".to_string();
    let racine = std::path::absolute(dir).map_err(|_| "Dossier de carte introuvable.".to_string())?;
    let texte = std::fs::read_to_string(racine.join("TileMapInfo.json"))
        .map_err(|_| "Le fichier TileMapInfo.json est introuvable dans ce dossier.".to_string())?;
    let meta: Value = serde_json::from_str(&texte).map_err(|_| invalide())?;
    let (x1, x2, y1, y2) = (nombre(meta.get("x1")), nombre(meta.get("x2")), nombre(meta.get("y1")), nombre(meta.get("y2")));
    let (zmin, zmax) = (nombre(meta.get("minZoom")), nombre(meta.get("maxZoom")));
    let entier = |z: f64| z.is_finite() && z.fract() == 0.0;
    if ![x1, x2, y1, y2].iter().all(|v| v.is_finite()) || x2 <= x1 || y2 <= y1 || !entier(zmin) || !entier(zmax)
        || !(0.0..=10.0).contains(&zmin) || zmax < zmin || zmax > 18.0 {
        return Err(invalide());
    }
    let version = [&meta["game"]["version"], &meta["version"]].into_iter().find(|v| vrai(v)).cloned()
        .unwrap_or_else(|| json!("générée localement"));
    let premiere = racine.join("Tiles").join(format!("{zmin}")).join("0").join("0.png");
    if !premiere.is_file() { return Err("La première tuile est absente. Exporte les tuiles à partir du zoom minimum indiqué.".into()); }
    let info = json!({ "x1": x1, "x2": x2, "y1": y1, "y2": y2, "minZoom": zmin as i64, "maxZoom": zmax as i64, "tileSize": 256,
        "version": version, "localGenerated": true });
    Ok(Jeu { racine, info: info.as_object().cloned().unwrap_or_default() })
}

impl Tuiles {
    /// `cache` : `<données>/Carte (cache)` (chemin fixe construit par l'appelant).
    pub fn new(cache: PathBuf) -> Self {
        Tuiles { cache, choisis: Mutex::new(HashMap::new()), en_vol: Mutex::new(HashMap::new()),
            source: "https://raw.githubusercontent.com/Unicor-p/SCS_Map_Tiles/master".into() }
    }

    /// Réglages actifs d'un jeu (base + dossier TsMap éventuel).
    pub(crate) fn info_jeu(&self, game: &str) -> Option<Map<String, Value>> {
        let c = CARTES.iter().find(|c| c.0 == game)?;
        let mut m = base(c);
        if let Some(j) = self.choisis.lock().ok()?.get(c.0) { m.extend(j.info.clone()); }
        Some(m)
    }

    /// `map.info()` : `{ets2: {dir, x1, x2, y1, y2, tileSize, minZoom, maxZoom, version, localGenerated}, ats: {…}}`.
    pub fn info(&self) -> Value {
        Value::Object(CARTES.iter().filter_map(|c| Some((c.0.to_string(), Value::Object(self.info_jeu(c.0)?)))).collect())
    }

    /// `carte.setTileset(game, dir)` : vérifie et retient un dossier exporté par TsMap. Renvoie les réglages
    /// du jeu (`selected` de `map.selectTileset`). La coquille enregistre ensuite le réglage et, en cas
    /// d'échec, remet l'ancien choix (`choisir_dossier` de l'ancien dossier, ou `oublier`).
    pub fn choisir_dossier(&self, game: &str, dir: &Path) -> Result<Value, String> {
        let g = code(game).ok_or_else(|| "Jeu de carte inconnu.".to_string())?;
        let j = lire_dossier(dir)?;
        self.choisis.lock().map_err(|_| "Carte indisponible.".to_string())?.insert(g, j);
        Ok(Value::Object(self.info_jeu(g).unwrap_or_default()))
    }

    /// `carte.setTileset(game, null)` : revient aux tuiles téléchargées.
    pub fn oublier(&self, game: &str) -> Result<(), String> {
        let g = code(game).ok_or_else(|| "Jeu de carte inconnu.".to_string())?;
        if let Ok(mut c) = self.choisis.lock() { c.remove(g); }
        Ok(())
    }

    /// `carte.loadTilesets(settings.mapTilesets)` : `{ets2?: chemin, ats?: chemin}` lus dans les réglages.
    /// Un dossier devenu invalide est ignoré (message sur la sortie d'erreur, comme le JS).
    pub fn charger(&self, map_tilesets: &Value) {
        for c in &CARTES {
            let Some(p) = map_tilesets.get(c.0).and_then(Value::as_str).filter(|p| !p.is_empty()) else { continue };
            if let Err(e) = self.choisir_dossier(c.0, Path::new(p)) { eprintln!("Carte {} ignorée : {e}", c.0); }
        }
    }

    pub(crate) fn dossier_choisi(&self, game: &str) -> Option<PathBuf> {
        self.choisis.lock().ok()?.get(game).map(|j| j.racine.clone())
    }
}

#[cfg(test)]
pub(crate) fn faux_tsmap(d: &Path, meta: &str) {
    std::fs::create_dir_all(d.join("Tiles/2/0")).unwrap();
    std::fs::write(d.join("TileMapInfo.json"), meta).unwrap();
    std::fs::write(d.join("Tiles/2/0/0.png"), b"PNG0").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;

    const META: &str = r#"{"x1": -100, "x2": "100", "y1": -50.5, "y2": 50, "minZoom": 2, "maxZoom": 9, "game": {"version": "1.53.1"}}"#;

    #[test]
    fn info_de_base() {
        let t = Tuiles::new("/cache".into());
        let i = t.info();
        assert_eq!(i["ets2"]["dir"], "ets2/latest");
        assert_eq!(i["ats"]["x1"], -127721.344);
        assert_eq!(i["ets2"]["tileSize"], 512);
        assert_eq!(i["ats"]["version"], "1.48");
        assert_eq!(i["ets2"]["localGenerated"], false);
    }

    #[test]
    fn dossier_tsmap() {
        let t = Tuiles::new("/cache".into());
        let d = dossier("tsmap");
        assert_eq!(t.choisir_dossier("gta", &d).unwrap_err(), "Jeu de carte inconnu.");
        assert!(t.choisir_dossier("ats", &d).unwrap_err().contains("introuvable"));
        faux_tsmap(&d, META);
        let s = t.choisir_dossier("ats", &d).unwrap();
        assert_eq!(s["localGenerated"], true);
        assert_eq!(s["tileSize"], 256);
        assert_eq!(s["x2"], 100.0);
        assert_eq!(s["minZoom"], 2);
        assert_eq!(s["version"], "1.53.1");
        assert_eq!(s["dir"], "ats/latest", "les réglages de base restent");
        assert_eq!(t.info()["ats"]["maxZoom"], 9);
        assert_eq!(t.info()["ets2"]["maxZoom"], 8);
        t.oublier("ats").unwrap();
        assert_eq!(t.info()["ats"]["maxZoom"], 8);
        assert_eq!(t.oublier("x").unwrap_err(), "Jeu de carte inconnu.");
        // charger : dossier valide pris, dossier invalide ignoré
        t.charger(&json!({ "ets2": d.to_string_lossy(), "ats": "/nulle/part" }));
        assert_eq!(t.info()["ets2"]["localGenerated"], true);
        assert_eq!(t.info()["ats"]["localGenerated"], false);
    }

    #[test]
    fn dossier_tsmap_invalide() {
        let t = Tuiles::new("/cache".into());
        for meta in ["pas du json", r#"{"x1": 1, "x2": 0, "y1": 0, "y2": 1, "minZoom": 0, "maxZoom": 1}"#,
            r#"{"x1": 0, "x2": 1, "y1": 0, "y2": 1, "minZoom": 0.5, "maxZoom": 1}"#,
            r#"{"x1": 0, "x2": 1, "y1": 0, "y2": 1, "minZoom": 2, "maxZoom": 19}"#,
            r#"{"x2": 1, "y1": 0, "y2": 1, "minZoom": 2, "maxZoom": 3}"#] {
            let d = dossier("tsmap-ko");
            faux_tsmap(&d, meta);
            assert_eq!(t.choisir_dossier("ets2", &d).unwrap_err(), "Le fichier TileMapInfo.json est invalide ou incomplet.", "{meta}");
        }
        let d = dossier("tsmap-sans-tuile");
        faux_tsmap(&d, r#"{"x1": 0, "x2": 1, "y1": 0, "y2": 1, "minZoom": 3, "maxZoom": 4, "version": 7}"#);
        assert!(t.choisir_dossier("ets2", &d).unwrap_err().starts_with("La première tuile est absente."));
        std::fs::create_dir_all(d.join("Tiles/3/0")).unwrap();
        std::fs::write(d.join("Tiles/3/0/0.png"), b"x").unwrap();
        assert_eq!(t.choisir_dossier("ets2", &d).unwrap()["version"], 7);
    }
}

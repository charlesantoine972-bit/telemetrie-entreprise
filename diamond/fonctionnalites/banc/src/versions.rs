//! Les trois versions de Truck & Coach Hub installées sur le PC : officielle, bêta (Electron) et Diamond (Tauri).
//! Sous Windows, on lit les programmes installés (registre « Uninstall » de l'utilisateur et de la machine) ;
//! à défaut, les dossiers d'installation habituels. Un chemin choisi à la main est prioritaire.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const CLES: [&str; 3] = ["officielle", "beta", "diamond"];

pub fn nom(cle: &str) -> &'static str {
    match cle { "beta" => "Bêta", "diamond" => "Diamond", _ => "Officielle" }
}

pub fn moteur(cle: &str) -> &'static str {
    if cle == "diamond" { "Tauri / Rust" } else { "Electron" }
}

/// Classe un nom de programme installé (« Truck and Coach Hub Beta 0.13.36-beta.11 »…).
pub fn classer(nom_affiche: &str) -> Option<&'static str> {
    let n = nom_affiche.to_lowercase();
    if !n.starts_with("truck and coach hub") && !n.starts_with("truck & coach hub") { return None; }
    if n.contains("launcher") { return None; }
    Some(if n.contains("diamond") { "diamond" } else if n.contains("beta") || n.contains("bêta") { "beta" } else { "officielle" })
}

/// Chemin de l'exe à partir de « DisplayIcon » (`"C:\…\app.exe",0`).
pub fn exe_depuis_icone(icone: &str) -> Option<PathBuf> {
    let s = icone.trim();
    let s = s.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map(|(a, _)| a).unwrap_or(s);
    let s = s.trim().trim_matches('"');
    s.to_lowercase().ends_with(".exe").then(|| PathBuf::from(s))
}

/// Dossiers habituels (installation par utilisateur), si le registre ne dit rien.
pub fn chemin_par_defaut(cle: &str, local: &Path) -> PathBuf {
    match cle {
        "diamond" => local.join("Truck and Coach Hub Diamond").join("truck-coach-hub-diamond.exe"),
        "beta" => local.join("Programs").join("Truck and Coach Hub Beta").join("Truck and Coach Hub Beta.exe"),
        _ => local.join("Programs").join("Truck and Coach Hub").join("Truck and Coach Hub.exe"),
    }
}

/// Programmes installés : (nom affiché, version, chemin de l'exe).
#[cfg(windows)]
fn installes() -> Vec<(String, String, PathBuf)> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let mut l = Vec::new();
    for racine in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(u) = RegKey::predef(racine).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall") else { continue };
        for nom in u.enum_keys().flatten() {
            let Ok(k) = u.open_subkey(&nom) else { continue };
            let affiche: String = k.get_value("DisplayName").unwrap_or_default();
            if classer(&affiche).is_none() { continue; }
            let version: String = k.get_value("DisplayVersion").unwrap_or_default();
            let icone: String = k.get_value("DisplayIcon").unwrap_or_default();
            if let Some(exe) = exe_depuis_icone(&icone) { l.push((affiche, version, exe)); }
        }
    }
    l
}
#[cfg(not(windows))]
fn installes() -> Vec<(String, String, PathBuf)> { Vec::new() }

/// Taille d'un dossier (octets), sans suivre les liens.
pub fn taille(dossier: &Path) -> u64 {
    let Ok(l) = std::fs::read_dir(dossier) else { return 0 };
    l.flatten().map(|e| match e.file_type() {
        Ok(t) if t.is_dir() => taille(&e.path()),
        Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
        _ => 0,
    }).sum()
}

/// Les trois versions, avec ce qui est trouvé. `choisis` : chemins choisis à la main ({cle: chemin}).
pub fn detecter(local: &Path, choisis: &Value) -> Value {
    let trouves = installes();
    let liste: Vec<Value> = CLES.iter().map(|cle| {
        let manuel = choisis[*cle].as_str().map(PathBuf::from).filter(|p| p.is_file());
        let registre = trouves.iter().find(|(n, _, e)| classer(n) == Some(*cle) && e.is_file());
        let defaut = Some(chemin_par_defaut(cle, local)).filter(|p| p.is_file());
        let exe = manuel.clone().or_else(|| registre.map(|r| r.2.clone())).or(defaut);
        let version = registre.map(|r| r.1.clone()).unwrap_or_default();
        let dossier = exe.as_ref().and_then(|e| e.parent().map(Path::to_path_buf));
        json!({
            "cle": cle, "nom": nom(cle), "moteur": moteur(cle), "trouve": exe.is_some(),
            "exe": exe.map(|e| e.to_string_lossy().into_owned()), "version": version, "manuel": manuel.is_some(),
            "taille": dossier.map(|d| taille(&d)),
        })
    }).collect();
    Value::Array(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classement_des_programmes() {
        assert_eq!(classer("Truck and Coach Hub 0.13.35"), Some("officielle"));
        assert_eq!(classer("Truck and Coach Hub Beta 0.13.36-beta.11"), Some("beta"));
        assert_eq!(classer("Truck and Coach Hub Diamond"), Some("diamond"));
        assert_eq!(classer("Truck and Coach Hub Launcher"), None);
        assert_eq!(classer("Euro Truck Simulator 2"), None);
    }

    #[test]
    fn exe_depuis_l_icone() {
        assert_eq!(exe_depuis_icone(r#""C:\A b\Truck and Coach Hub.exe",0"#), Some(PathBuf::from(r"C:\A b\Truck and Coach Hub.exe")));
        assert_eq!(exe_depuis_icone(r"C:\D\truck-coach-hub-diamond.exe"), Some(PathBuf::from(r"C:\D\truck-coach-hub-diamond.exe")));
        assert_eq!(exe_depuis_icone(r"C:\D\icone.ico"), None);
    }

    #[test]
    fn detection_et_taille() {
        let d = std::env::temp_dir().join(format!("tch-banc-{}", std::process::id()));
        let exe = chemin_par_defaut("diamond", &d);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, vec![0u8; 1000]).unwrap();
        let v = detecter(&d, &json!({}));
        assert_eq!(v[2]["trouve"], true);
        assert_eq!(v[2]["taille"], 1000);
        assert_eq!(v[0]["trouve"], false);
        let _ = std::fs::remove_dir_all(&d);
    }
}

//! Atelier : profils, copies, sauvegardes (lecture), console, caméras, convoi. Réponses `{ok, data}`.
//! Tout passe par tch-atelier, hors du fil de l'interface (déchiffrement, copies de dossiers).
use crate::noyau::{bloquant, ok_data, texte};
use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

type Rep = Result<Value, String>;

async fn faire(app: &AppHandle, f: impl FnOnce(&tch_atelier::Atelier) -> Rep + Send + 'static) -> Rep {
    bloquant(app, move |n| ok_data(f(&n.atelier))).await
}

macro_rules! sans_argument {
    ($($nom:ident => $methode:ident),* $(,)?) => {$(
        #[tauri::command]
        pub async fn $nom(app: AppHandle) -> Rep { faire(&app, |a| a.$methode()).await }
    )*};
}
macro_rules! un_texte {
    ($($nom:ident($arg:ident) => $methode:ident),* $(,)?) => {$(
        #[tauri::command]
        pub async fn $nom(app: AppHandle, $arg: Value) -> Rep { let x = texte(&$arg); faire(&app, move |a| a.$methode(&x)).await }
    )*};
}
macro_rules! deux_textes {
    ($($nom:ident($a1:ident, $a2:ident) => $methode:ident),* $(,)?) => {$(
        #[tauri::command]
        pub async fn $nom(app: AppHandle, $a1: Value, $a2: Value) -> Rep {
            let (x, y) = (texte(&$a1), texte(&$a2));
            faire(&app, move |a| a.$methode(&x, &y)).await
        }
    )*};
}
macro_rules! jeu_et_choix {
    ($($nom:ident($arg:ident) => $methode:ident),* $(,)?) => {$(
        #[tauri::command]
        pub async fn $nom(app: AppHandle, game: Value, $arg: Value) -> Rep {
            let (g, oui) = (texte(&game), crate::commandes::vrai(&$arg));
            faire(&app, move |a| a.$methode(&g, oui)).await
        }
    )*};
}

sans_argument!(atelier_etat => status, atelier_profils => profiles, atelier_profils_supprimes => deleted_profiles,
    atelier_editeur => editor_info);
un_texte!(atelier_analyser(id) => analyze, atelier_copier(id) => backup, atelier_supprimer_profil(id) => delete_profile,
    atelier_purger(id) => purge_deleted, atelier_console(game) => console_state, atelier_sauvegardes(id) => slots,
    atelier_cams(game) => cams, atelier_convoi(game) => convoy);
deux_textes!(atelier_dupliquer(id, name) => duplicate, atelier_restaurer(id, name) => restore,
    atelier_supprimer_copie(id, name) => delete_backup, atelier_bilan(id, slot) => summary);
jeu_et_choix!(atelier_regler_console(on) => set_console, atelier_regler_convoi(big) => set_convoy);

/// `atelier.apply(id, slot, edits)` : modifie une sauvegarde (fonctionnalites/atelier/src/edition.rs), hors du fil principal.
#[tauri::command]
pub async fn atelier_modifier(app: AppHandle, id: Value, slot: Value, edits: Value) -> Rep {
    let (i, s) = (texte(&id), texte(&slot));
    faire(&app, move |a| a.apply(&i, &s, &edits)).await
}

/// `atelier.copyConfig(from, to, files)`
#[tauri::command]
pub async fn atelier_copier_reglages(app: AppHandle, from: Value, to: Value, files: Value) -> Rep {
    let (de, vers) = (texte(&from), texte(&to));
    let liste: Vec<String> = files.as_array().map(|l| l.iter().map(texte).collect()).unwrap_or_default();
    faire(&app, move |a| a.copy_config(&de, &vers, &liste)).await
}

/// `atelier.openBackups()` : ouvre le dossier fixe des copies du Hub (créé si besoin).
#[tauri::command]
pub async fn atelier_ouvrir_copies(app: AppHandle) -> Rep {
    let a = app.clone();
    bloquant(&app, move |n| ok_data(n.atelier.dossier_copies().and_then(|d| {
        a.opener().open_path(d.to_string_lossy(), None::<&str>).map_err(|e| format!("Dossier impossible à ouvrir : {e}"))?;
        Ok(json!(true))
    }))).await
}

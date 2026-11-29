//! Une mesure : lancer une version, chronométrer l'apparition de sa fenêtre, relever la mémoire (15 s après le
//! lancement) et le processeur au repos (entre 5 s et 15 s, avant le lancement automatique de la préparation de
//! la carte à 20 s), puis fermer tous ses processus.
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub const DEBUT_CPU: Duration = Duration::from_secs(5);
pub const FIN: Duration = Duration::from_secs(15);

fn rafraichir(s: &mut System) {
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu().with_exe(sysinfo::UpdateKind::OnlyIfNotSet).without_tasks());
}

/// Le processus lancé et tous ses descendants.
pub fn arbre(s: &System, racine: Pid) -> HashSet<Pid> {
    let mut a: HashSet<Pid> = [racine].into();
    loop {
        let avant = a.len();
        // Sous Linux, sysinfo liste aussi les fils d'exécution (threads) : on ne garde que les vrais processus.
        for (pid, p) in s.processes() { if p.thread_kind().is_none() && p.parent().is_some_and(|q| a.contains(&q)) { a.insert(*pid); } }
        if a.len() == avant { return a; }
    }
}

/// Déjà ouverte ? (la mesure serait fausse : l'appli se contenterait de réveiller la fenêtre existante)
pub fn deja_ouverte(exe: &Path) -> bool {
    let mut s = System::new();
    rafraichir(&mut s);
    s.processes().values().any(|p| p.exe().is_some_and(|e| e == exe))
}

#[cfg(windows)]
fn fenetre_visible(pids: &HashSet<u32>) -> bool {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible};
    struct Ctx<'a> { pids: &'a HashSet<u32>, trouve: bool }
    unsafe extern "system" fn rappel(h: HWND, l: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(l as *mut Ctx) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if ctx.pids.contains(&pid) && unsafe { IsWindowVisible(h) } != 0 {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if unsafe { GetWindowRect(h, &mut r) } != 0 && r.right - r.left >= 400 && r.bottom - r.top >= 300 {
                ctx.trouve = true;
                return 0;
            }
        }
        1
    }
    let mut ctx = Ctx { pids, trouve: false };
    unsafe { EnumWindows(Some(rappel), &mut ctx as *mut Ctx as LPARAM) };
    ctx.trouve
}
#[cfg(not(windows))]
fn fenetre_visible(_: &HashSet<u32>) -> bool { false }

fn fermer(s: &mut System, racine: Pid) {
    for _ in 0..50 {
        rafraichir(s);
        let a = arbre(s, racine);
        let vivants: Vec<_> = a.iter().filter_map(|p| s.process(*p)).collect();
        if vivants.is_empty() { return; }
        for p in vivants { p.kill(); }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Lance `exe` et le mesure. `{demarrage_ms (Windows), memoire_mo, processeur_pct, processus}`.
pub fn mesurer(exe: &Path) -> Result<Value, String> {
    if deja_ouverte(exe) { return Err("Cette version est déjà ouverte : ferme-la avant le test.".into()); }
    let coeurs = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let mut s = System::new();
    let t0 = Instant::now();
    let mut enfant = Command::new(exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn()
        .map_err(|e| format!("Lancement impossible : {e}"))?;
    let racine = Pid::from_u32(enfant.id());
    let (mut demarrage, mut cpu_debut): (Option<u128>, Option<(Instant, u64)>) = (None, None);
    let resultat = loop {
        std::thread::sleep(Duration::from_millis(50));
        rafraichir(&mut s);
        let a = arbre(&s, racine);
        if !matches!(enfant.try_wait(), Ok(None)) { break Err("L'appli s'est fermée toute seule (déjà ouverte ailleurs ?).".to_string()); }
        if demarrage.is_none() && fenetre_visible(&a.iter().map(|p| p.as_u32()).collect()) { demarrage = Some(t0.elapsed().as_millis()); }
        let cpu = || a.iter().filter_map(|p| s.process(*p)).map(|p| p.accumulated_cpu_time()).sum::<u64>();
        if cpu_debut.is_none() && t0.elapsed() >= DEBUT_CPU { cpu_debut = Some((Instant::now(), cpu())); }
        if t0.elapsed() >= FIN {
            let memoire: u64 = a.iter().filter_map(|p| s.process(*p)).map(|p| p.memory()).sum();
            let processeur = cpu_debut.map(|(t, c)| {
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                ((cpu().saturating_sub(c)) as f64 / (ms * coeurs) * 1000.0).round() / 10.0
            });
            break Ok(json!({ "demarrage_ms": demarrage, "memoire_mo": (memoire as f64 / 1048576.0).round(),
                "processeur_pct": processeur, "processus": a.len() }));
        }
    };
    fermer(&mut s, racine);
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesure_d_un_programme_qui_dure() {
        // Programme « appli » de test : dort plus de 15 s (sh sous Linux, ping sous Windows).
        #[cfg(not(windows))]
        let exe = std::path::PathBuf::from("/bin/sleep");
        #[cfg(windows)]
        let exe = std::path::PathBuf::from(r"C:\Windows\System32\ping.exe");
        if !exe.is_file() { return; }
        // `sleep` / `ping` sans argument s'arrêtent aussitôt : on vérifie le cas « fermée toute seule ».
        let r = mesurer(&exe);
        assert!(r.is_err(), "{r:?}");
    }

    #[test]
    fn arbre_d_un_processus_inconnu() {
        let s = System::new();
        assert_eq!(arbre(&s, Pid::from_u32(u32::MAX - 1)).len(), 1);
    }
}

//! Mode « benchmark » (Windows) : la version est lancée RÉDUITE dans la barre des tâches, sans prendre le focus
//! (comme un raccourci réglé sur « Réduite »). Elle tourne normalement (fenêtre, page, processus) mais rien ne
//! s'ouvre devant le joueur. Si une appli ignore cette consigne et s'affiche quand même, le launcher la réduit
//! aussitôt (au plus 50 ms à l'écran).
//!
//! Essai écarté (workflow, 29 nov.) : un bureau Windows caché (CreateDesktop). Diamond s'y ferme aussitôt : le moteur
//! web (WebView2, comme Chromium) crée lui-même un bureau à part pour son bac à sable et refuse d'être imbriqué.
use std::collections::HashSet;
use std::path::Path;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::{CreateProcessW, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, ShowWindow, GW_OWNER, SW_SHOWMINNOACTIVE};

fn large(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Lance `exe` réduit, sans focus ; renvoie le numéro du processus.
pub fn lancer_reduit(exe: &Path) -> Result<u32, String> {
    let mut ligne = large(&format!("\"{}\"", exe.display()));
    let dossier = large(&exe.parent().unwrap_or(exe).display().to_string());
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    si.dwFlags = STARTF_USESHOWWINDOW;
    si.wShowWindow = SW_SHOWMINNOACTIVE as u16;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { CreateProcessW(std::ptr::null(), ligne.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, 0, std::ptr::null(), dossier.as_ptr(), &si, &mut pi) };
    if ok == 0 { return Err(format!("Lancement impossible ({}).", std::io::Error::last_os_error())); }
    unsafe { CloseHandle(pi.hThread); CloseHandle(pi.hProcess); }
    Ok(pi.dwProcessId)
}

/// La fenêtre principale d'un de ces processus est-elle là (réduite, ou affichée en grand) ? Si elle est
/// affichée en grand alors qu'on la voulait réduite, elle est réduite tout de suite.
pub fn fenetre_prete(pids: &HashSet<u32>, reduire: bool) -> bool {
    struct Ctx<'a> { pids: &'a HashSet<u32>, reduire: bool, trouve: bool }
    unsafe extern "system" fn rappel(h: HWND, l: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(l as *mut Ctx) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        // Fenêtre principale : visible, sans propriétaire (pas une infobulle ni un menu)
        if !ctx.pids.contains(&pid) || unsafe { IsWindowVisible(h) } == 0 || !unsafe { GetWindow(h, GW_OWNER) }.is_null() { return 1; }
        if unsafe { IsIconic(h) } != 0 { ctx.trouve = true; return 0; }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if unsafe { GetWindowRect(h, &mut r) } != 0 && r.right - r.left >= 400 && r.bottom - r.top >= 300 {
            if ctx.reduire { unsafe { ShowWindow(h, SW_SHOWMINNOACTIVE) }; }
            ctx.trouve = true;
            return 0;
        }
        1
    }
    let mut ctx = Ctx { pids, reduire, trouve: false };
    unsafe { EnumWindows(Some(rappel), &mut ctx as *mut Ctx as LPARAM) };
    ctx.trouve
}

//! Mode « benchmark » (Windows) : la version est lancée sur un BUREAU CACHÉ, créé pour l'occasion. Elle tourne
//! normalement (fenêtre, page, processus), mais rien n'apparaît sur l'écran du joueur. Ses processus enfants
//! (moteur web, GPU…) héritent de ce bureau. Le bureau disparaît quand ses fenêtres sont fermées.
use std::collections::HashSet;
use std::path::Path;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, EnumDesktopWindows, HDESK, DESKTOP_CREATEWINDOW, DESKTOP_ENUMERATE, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS};
use windows_sys::Win32::System::Threading::{CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowThreadProcessId, IsWindowVisible};

fn large(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Bureau caché (fermé à la destruction).
pub struct Bureau { h: HDESK, nom: Vec<u16> }
impl Drop for Bureau { fn drop(&mut self) { unsafe { CloseDesktop(self.h) }; } }

impl Bureau {
    pub fn creer() -> Result<Self, String> {
        let nom = large(&format!("TCH-Banc-{}", std::process::id()));
        let acces = DESKTOP_CREATEWINDOW | DESKTOP_ENUMERATE | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS | 0x0002_0000 /* READ_CONTROL */;
        let h = unsafe { CreateDesktopW(nom.as_ptr(), std::ptr::null(), std::ptr::null(), 0, acces, std::ptr::null()) };
        if h.is_null() { return Err("Bureau caché impossible à créer : utilise le mode visible.".into()); }
        Ok(Bureau { h, nom })
    }

    /// Lance `exe` sur ce bureau ; renvoie le numéro du processus.
    pub fn lancer(&self, exe: &Path) -> Result<u32, String> {
        let mut ligne = large(&format!("\"{}\"", exe.display()));
        let dossier = large(&exe.parent().unwrap_or(exe).display().to_string());
        let mut bureau = self.nom.clone();
        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.lpDesktop = bureau.as_mut_ptr();
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let ok = unsafe { CreateProcessW(std::ptr::null(), ligne.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, 0, std::ptr::null(), dossier.as_ptr(), &si, &mut pi) };
        if ok == 0 { return Err(format!("Lancement impossible ({}).", std::io::Error::last_os_error())); }
        unsafe { CloseHandle(pi.hThread); CloseHandle(pi.hProcess); }
        Ok(pi.dwProcessId)
    }

    /// Une fenêtre principale (au moins 400 × 300) d'un de ces processus est-elle affichée sur ce bureau ?
    pub fn fenetre_visible(&self, pids: &HashSet<u32>) -> bool {
        struct Ctx<'a> { pids: &'a HashSet<u32>, trouve: bool }
        unsafe extern "system" fn rappel(h: HWND, l: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(l as *mut Ctx) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, &mut pid) };
            if ctx.pids.contains(&pid) && unsafe { IsWindowVisible(h) } != 0 {
                let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if unsafe { GetWindowRect(h, &mut r) } != 0 && r.right - r.left >= 400 && r.bottom - r.top >= 300 { ctx.trouve = true; return 0; }
            }
            1
        }
        let mut ctx = Ctx { pids, trouve: false };
        unsafe { EnumDesktopWindows(self.h, Some(rappel), &mut ctx as *mut Ctx as LPARAM) };
        ctx.trouve
    }
}

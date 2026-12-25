//! Le parti che esistono solo su Windows: collegamenti, elenco delle app installate, finestre.
//! Sugli altri sistemi le stesse funzioni non fanno nulla, così il resto del launcher si prova ovunque.
use std::path::Path;

pub const TITOLO: &str = "Fucina Launcher";
/// Identità sulla barra delle applicazioni: launcher e app sono lo stesso programma, quindi fissare l'app fissa il launcher.
#[cfg(windows)]
pub const IDENTITA: &str = "OrsooTR.Fucina";

#[derive(Clone, Copy, PartialEq)]
pub enum Tono {
    Info,
    Errore,
    Domanda,
}

#[cfg(windows)]
mod vero {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::PathBuf;
    use windows::core::{w, Interface, GUID, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
    use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, WaitForInputIdle, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, SetCurrentProcessExplicitAppUserModelID, ShellExecuteW, ShellLink, KF_FLAG_DEFAULT};
    use windows::Win32::UI::WindowsAndMessaging::*;

    const CHIAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Fucina");
    const NOME_LNK: &str = "Fucina.lnk";

    fn lungo(p: &Path) -> HSTRING {
        HSTRING::from_wide(&p.as_os_str().encode_wide().collect::<Vec<_>>()).unwrap_or_default()
    }
    fn nota(id: &GUID) -> Option<PathBuf> {
        unsafe {
            let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, HANDLE::default()).ok()?;
            let r = p.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(p.0 as _));
            r
        }
    }
    fn dove() -> Vec<PathBuf> {
        [&FOLDERID_Desktop, &FOLDERID_Programs].into_iter().filter_map(nota).map(|d| d.join(NOME_LNK)).collect()
    }
    fn link() -> windows::core::Result<IShellLinkW> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
        }
    }

    pub fn collegamenti(exe: &Path) -> Result<(), String> {
        let fai = |f: &Path| -> windows::core::Result<()> {
            unsafe {
                let l = link()?;
                l.SetPath(&lungo(exe))?;
                l.SetWorkingDirectory(&lungo(exe.parent().unwrap_or(exe)))?;
                l.SetIconLocation(&lungo(exe), 0)?;
                l.SetDescription(w!("Editor 3D di VFX e animazioni per Roblox"))?;
                identita(&l);
                l.cast::<IPersistFile>()?.Save(&lungo(f), true)
            }
        };
        let e: Vec<String> = dove().iter().filter_map(|f| fai(f).err().map(|e| format!("{}: {}", f.display(), e.message()))).collect();
        if e.is_empty() { Ok(()) } else { Err(e.join("; ")) }
    }
    /// Scrive l'identità dentro il collegamento, così Windows lo riconosce come il collegamento di Fucina.
    unsafe fn identita(l: &IShellLinkW) {
        use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PROPERTYKEY};
        const CHIAVE_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
        if let Ok(s) = l.cast::<IPropertyStore>() {
            let v = windows::core::PROPVARIANT::from(IDENTITA);
            let _ = s.SetValue(&CHIAVE_ID, &v).and_then(|_| s.Commit());
        }
    }
    /// Toglie solo i collegamenti che portano davvero a questo launcher.
    pub fn togli_collegamenti(exe: &Path) {
        for f in dove() {
            let nostro = || -> windows::core::Result<bool> {
                unsafe {
                    let l = link()?;
                    l.cast::<IPersistFile>()?.Load(&lungo(&f), STGM_READ)?;
                    let mut b = [0u16; 1024];
                    l.GetPath(&mut b, std::ptr::null_mut(), 0)?;
                    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
                    Ok(String::from_utf16_lossy(&b[..n]).eq_ignore_ascii_case(&exe.to_string_lossy()))
                }
            };
            if f.exists() && nostro().unwrap_or(false) {
                let _ = std::fs::remove_file(f);
            }
        }
    }

    /// Voce in Impostazioni → App installate.
    pub fn registra(exe: &Path, versione: &str, kb: u32) -> Result<(), String> {
        let s = |n: &str, v: &str| -> Result<(), String> {
            let d = HSTRING::from(v);
            let mut b: Vec<u16> = d.as_wide().to_vec();
            b.push(0);
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, CHIAVE, &HSTRING::from(n), REG_SZ.0, Some(b.as_ptr() as _), (b.len() * 2) as u32) }.ok().map_err(|e| e.message())
        };
        let n = |n: &str, v: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, CHIAVE, &HSTRING::from(n), REG_DWORD.0, Some(&v as *const u32 as _), 4) }.ok().map_err(|e| e.message());
        let e = exe.to_string_lossy();
        s("DisplayName", "Fucina")?;
        s("DisplayVersion", versione)?;
        s("Publisher", "OrsooTR")?;
        s("DisplayIcon", &e)?;
        s("InstallLocation", &exe.parent().unwrap_or(exe).to_string_lossy())?;
        s("UninstallString", &format!("\"{e}\" --disinstalla"))?;
        s("URLInfoAbout", &format!("https://github.com/{}", crate::rete::REPO))?;
        n("EstimatedSize", kb)?;
        n("NoModify", 1)?;
        n("NoRepair", 1)
    }
    pub fn deregistra() {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, CHIAVE);
        }
    }

    pub fn avviso(testo: &str, tono: Tono) -> bool {
        let t = match tono {
            Tono::Info => MB_OK | MB_ICONINFORMATION,
            Tono::Errore => MB_OK | MB_ICONERROR,
            Tono::Domanda => MB_YESNO | MB_ICONQUESTION,
        };
        let r = unsafe { MessageBoxW(HWND::default(), &HSTRING::from(testo), &HSTRING::from(TITOLO), t | MB_SETFOREGROUND) };
        r == IDYES || r == IDOK
    }
    pub fn apri(cosa: &str) {
        unsafe {
            ShellExecuteW(HWND::default(), w!("open"), &HSTRING::from(cosa), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    }
    /// Aspetta che il programma appena aperto abbia la sua finestra pronta.
    pub fn aspetta_finestra(p: &std::process::Child, ms: u32) {
        unsafe {
            WaitForInputIdle(HANDLE(p.as_raw_handle() as _), ms);
        }
    }
    pub fn chi_sono() {
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(IDENTITA));
        }
    }
    pub fn angoli(h: isize) {
        let v = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(HWND(h as _), DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as _, std::mem::size_of_val(&v) as u32);
        }
    }

    fn mostra(h: HWND) {
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }
    /// Riporta davanti il launcher già aperto.
    pub fn mostra_launcher() -> bool {
        unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(TITOLO)) }.map(mostra).is_ok()
    }
    /// La finestra di una Fucina già aperta, riconosciuta dal nome del suo eseguibile.
    fn finestra_app() -> Option<HWND> {
        unsafe extern "system" fn guarda(h: HWND, l: LPARAM) -> BOOL {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 {
                return true.into();
            }
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
            let (mut b, mut n) = ([0u16; 1024], 1024u32);
            let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
            let _ = CloseHandle(p);
            // un'app aperta durante un aggiornamento ha l'eseguibile rinominato in fucina.exe.vecchio-…
            if r.is_ok() && String::from_utf16_lossy(&b[..n as usize]).to_lowercase().rsplit('\\').next().is_some_and(|f| f.starts_with("fucina.exe")) {
                *(l.0 as *mut HWND) = h;
                return false.into();
            }
            true.into()
        }
        let mut h = HWND::default();
        unsafe {
            let _ = EnumWindows(Some(guarda), LPARAM(&mut h as *mut HWND as isize));
        }
        (!h.is_invalid()).then_some(h)
    }
    pub fn app_aperta() -> bool {
        finestra_app().is_some()
    }
    pub fn mostra_app() -> bool {
        finestra_app().map(mostra).is_some()
    }
}

#[cfg(not(windows))]
mod vero {
    use super::*;
    pub fn collegamenti(_: &Path) -> Result<(), String> { Ok(()) }
    pub fn togli_collegamenti(_: &Path) {}
    pub fn registra(_: &Path, _: &str, _: u32) -> Result<(), String> { Ok(()) }
    pub fn deregistra() {}
    pub fn avviso(testo: &str, tono: Tono) -> bool { eprintln!("{testo}"); tono != Tono::Domanda }
    pub fn apri(cosa: &str) { println!("apro {cosa}"); }
    pub fn aspetta_finestra(_: &std::process::Child, _: u32) {}
    pub fn chi_sono() {}
    pub fn mostra_launcher() -> bool { false }
    pub fn app_aperta() -> bool { std::env::var_os("FUCINA_PROVA_APERTA").is_some() }
    pub fn mostra_app() -> bool { app_aperta() }
}
pub use vero::*;

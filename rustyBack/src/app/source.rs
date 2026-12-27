//! Trouver l'application d'où vient un texte copié, par exemple « Google Chrome ».
//!
//! Windows sait en général quelle fenêtre a rempli le presse-papiers. Sinon, on
//! suppose que c'est la fenêtre active au moment de la copie.

use std::cell::RefCell;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::DataExchange::GetClipboardOwner;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::to_wide;

/// Au-delà, le nom est coupé (en caractères).
const MAX_LENGTH: usize = 40;

/// Affiche les applications du Microsoft Store à leur place.
const STORE_FRAME: &str = "ApplicationFrameHost.exe";

thread_local! {
    /// Le dernier programme trouvé et son nom : on copie souvent plusieurs fois
    /// depuis la même application, inutile de relire son fichier.
    static LAST: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
}

/// Le nom de l'application qui vient de copier, ou un texte vide si inconnue.
pub fn current() -> String {
    let (owner, active) = unsafe { (GetClipboardOwner(), GetForegroundWindow()) };
    let Some(path) = program_path(owner).or_else(|| program_path(active)) else {
        return String::new();
    };
    LAST.with_borrow_mut(|(last_path, last_name)| {
        if *last_path != path {
            *last_name = program_name(&path);
            *last_path = path;
        }
        last_name.clone()
    })
}

/// Le fichier .exe du programme à qui appartient une fenêtre.
fn program_path(window: HWND) -> Option<String> {
    let process = process_of(window);
    let path = path_of(process)?;
    if !path.ends_with(STORE_FRAME) {
        return Some(path);
    }
    // La vraie application est une fenêtre à l'intérieur du cadre.
    let mut search = (process, 0);
    unsafe { EnumChildWindows(window, Some(find_other_process), &raw mut search as LPARAM) };
    path_of(search.1)
}

/// Appelé par Windows pour chaque fenêtre intérieure. Renvoie 0 pour arrêter.
unsafe extern "system" fn find_other_process(window: HWND, search: LPARAM) -> i32 {
    // Sûr : `search` est la variable de `program_path`, qui attend notre retour.
    let search = unsafe { &mut *(search as *mut (u32, u32)) };
    let process = process_of(window);
    if process == search.0 {
        return 1;
    }
    search.1 = process;
    0
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    if !window.is_null() {
        unsafe { GetWindowThreadProcessId(window, &mut process) };
    }
    process
}

fn path_of(process: u32) -> Option<String> {
    if process == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return None;
        }
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let found = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(handle);
        (found != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// Le nom lisible d'un programme : sa description, sinon le nom de son fichier.
fn program_name(path: &str) -> String {
    let file_name = || {
        let stem = Path::new(path).file_stem()?;
        Some(stem.to_string_lossy().into_owned())
    };
    let name = description(path).or_else(file_name).unwrap_or_default();
    let name = name.trim();
    // Le Bloc-notes, par exemple, se décrit comme « Notepad.exe ».
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name.chars().take(MAX_LENGTH).collect()
}

/// La description écrite dans le fichier .exe par son éditeur.
fn description(path: &str) -> Option<String> {
    let path = to_wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        // Des u32 et non des octets, pour que les données soient bien alignées.
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        // Renvoie l'adresse et la longueur d'une information du fichier.
        let query = |name: &str| {
            let (mut value, mut length) = (null_mut(), 0);
            let name = to_wide(name);
            let found =
                VerQueryValueW(data.as_ptr().cast(), name.as_ptr(), &mut value, &mut length);
            (found != 0 && !value.is_null() && length > 0).then_some((value, length as usize))
        };
        // La langue et l'encodage dans lesquels la description est rangée.
        let (language, size) = query("\\VarFileInfo\\Translation")?;
        if size < 4 {
            return None;
        }
        let [language, encoding] = language.cast::<[u16; 2]>().read_unaligned();
        let (text, length) = query(&format!(
            "\\StringFileInfo\\{language:04x}{encoding:04x}\\FileDescription"
        ))?;
        let units = std::slice::from_raw_parts(text.cast::<u16>(), length);
        let end = units.iter().position(|&u| u == 0).unwrap_or(length);
        let text = String::from_utf16_lossy(&units[..end]);
        (!text.trim().is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_names_are_readable() {
        let windows = std::env::var("WINDIR").unwrap();
        let name = program_name(&format!("{windows}\\explorer.exe"));
        assert!(!name.is_empty() && !name.ends_with(".exe"), "{name}");
        // Un fichier introuvable : on garde son nom.
        assert_eq!(program_name("C:\\absent\\outil.exe"), "outil");
    }

    #[test]
    fn unknown_window_has_no_program() {
        assert_eq!(program_path(null_mut()), None);
        assert!(path_of(std::process::id()).unwrap().ends_with(".exe"));
    }
}

//! Lire et écrire dans le presse-papiers de Windows (remplace `pyperclip`).
//!
//! `unsafe` signifie : "Rust ne peut pas vérifier cet appel, c'est à nous de
//! respecter la documentation de Windows". On le cantonne à ces petits modules.

use std::cell::Cell;
use std::ptr::copy_nonoverlapping;

use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Threading::Sleep;

use super::to_wide;

/// Identifiant Windows du format "texte Unicode".
const CF_UNICODETEXT: u32 = 13;

pub enum Content {
    Text(Vec<u16>),
    /// Image, fichiers, mot de passe... : on laisse Windows s'en occuper.
    Other,
    Empty,
}

thread_local! {
    static IS_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Le presse-papiers ouvert. Il est refermé automatiquement quand cette
/// valeur est détruite (`Drop`), un peu comme le `with` de Python.
struct OpenedClipboard;

impl OpenedClipboard {
    fn open(hwnd: HWND) -> Option<Self> {
        // Windows peut nous rappeler pendant qu'on attend une autre application :
        // on refuse alors de l'ouvrir une deuxième fois.
        if IS_OPEN.get() {
            return None;
        }
        // Une seule application peut l'ouvrir à la fois : on retente brièvement.
        for attempt in 0..5 {
            if attempt > 0 {
                unsafe { Sleep(2) };
            }
            if unsafe { OpenClipboard(hwnd) } != 0 {
                IS_OPEN.set(true);
                return Some(Self);
            }
        }
        None
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
        IS_OPEN.set(false);
    }
}

/// Numéro que Windows augmente à chaque modification du presse-papiers.
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Vrai si le contenu actuel a été écrit par nous.
pub fn is_owned_by(hwnd: HWND) -> bool {
    unsafe { GetClipboardOwner() == hwnd }
}

/// Lit le presse-papiers. `None` : une autre application l'utilise, réessayer.
pub fn read(hwnd: HWND) -> Option<Content> {
    let _clipboard = OpenedClipboard::open(hwnd)?;

    if unsafe { CountClipboardFormats() } == 0 {
        return Some(Content::Empty);
    }
    if is_private() || unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
        return Some(Content::Other);
    }
    Some(match read_text() {
        Some(text) if text.is_empty() => Content::Empty,
        Some(text) => Content::Text(text),
        None => Content::Other,
    })
}

/// Les gestionnaires de mots de passe marquent leurs copies avec ces formats
/// pour demander aux outils comme le nôtre de ne pas les enregistrer.
fn is_private() -> bool {
    [
        "ExcludeClipboardContentFromMonitorProcessing",
        "Clipboard Viewer Ignore",
    ]
    .iter()
    .any(|name| unsafe {
        let format = RegisterClipboardFormatW(to_wide(name).as_ptr());
        format != 0 && IsClipboardFormatAvailable(format) != 0
    }) || is_excluded_from_history()
}

/// Même idée, avec un format qui contient 0 (« ne pas garder ») ou 1.
fn is_excluded_from_history() -> bool {
    unsafe {
        let format = RegisterClipboardFormatW(to_wide("CanIncludeInClipboardHistory").as_ptr());
        if format == 0 || IsClipboardFormatAvailable(format) == 0 {
            return false;
        }
        let handle = GetClipboardData(format);
        if handle.is_null() || GlobalSize(handle) < 4 {
            return false;
        }
        let data = GlobalLock(handle) as *const u32;
        if data.is_null() {
            return false;
        }
        let allowed = data.read_unaligned();
        GlobalUnlock(handle);
        allowed == 0
    }
}

/// À appeler uniquement quand le presse-papiers est ouvert.
fn read_text() -> Option<Vec<u16>> {
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return None;
        }
        let data = GlobalLock(handle) as *const u16;
        if data.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(data, GlobalSize(handle) / 2);
        // Le texte s'arrête au premier zéro.
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        let text = units[..end].to_vec();
        GlobalUnlock(handle);
        Some(text)
    }
}

/// Remplace le contenu du presse-papiers. Renvoie `false` en cas d'échec.
pub fn write(hwnd: HWND, text: &[u16]) -> bool {
    unsafe {
        // Windows exige que le texte soit dans un bloc de mémoire "global".
        // ZEROINIT nous donne le zéro final.
        let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, (text.len() + 1) * 2);
        if handle.is_null() {
            return false;
        }
        let data = GlobalLock(handle) as *mut u16;
        if data.is_null() {
            GlobalFree(handle);
            return false;
        }
        copy_nonoverlapping(text.as_ptr(), data, text.len());
        GlobalUnlock(handle);

        let written = match OpenedClipboard::open(hwnd) {
            Some(_clipboard) => {
                EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, handle).is_null()
            }
            None => false,
        };
        // En cas de succès, le bloc appartient à Windows : ne surtout pas le libérer.
        if !written {
            GlobalFree(handle);
        }
        written
    }
}

/// Demande à Windows d'envoyer `WM_CLIPBOARDUPDATE` à notre fenêtre à chaque copie.
pub fn listen(hwnd: HWND) -> bool {
    unsafe { AddClipboardFormatListener(hwnd) != 0 }
}

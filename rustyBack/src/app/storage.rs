//! Les fichiers de l'application, dans `%APPDATA%\rustyClipboad`.
//!
//! L'historique peut contenir des textes personnels : il est chiffré par Windows
//! (DPAPI) et ne peut être relu que depuis ton compte utilisateur.

use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::{fs, io, slice};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::*;

use super::history::History;
use super::hud;
use super::protocol::Settings;

const SETTINGS_FILE: &str = "settings.bin";
const HISTORY_FILE: &str = "history.bin";
const HUD_FILE: &str = "hud.bin";

fn path(file: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("APPDATA")?).join("rustyClipboad");
    fs::create_dir_all(&folder).ok()?;
    Some(folder.join(file))
}

/// Écrit à côté puis remplace : une coupure ne peut pas abîmer l'ancien fichier.
fn write(file: &str, bytes: &[u8]) -> bool {
    let Some(target) = path(file) else {
        return false;
    };
    let temporary = target.with_extension("tmp");
    fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, &target))
        .is_ok()
}

pub fn load_settings() -> Settings {
    path(SETTINGS_FILE)
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| Settings::decode(&bytes))
        .unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> bool {
    write(SETTINGS_FILE, &settings.encode())
}

pub fn load_hud() -> hud::Saved {
    path(HUD_FILE)
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| hud::Saved::decode(&bytes))
        .unwrap_or_default()
}

pub fn save_hud(saved: &hud::Saved) -> bool {
    write(HUD_FILE, &saved.encode())
}

pub fn load_history() -> History {
    let Some(path) = path(HISTORY_FILE) else {
        return History::new();
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return History::new(),
        Err(_) => Vec::new(),
    };
    let history = crypt(&bytes, false).and_then(|bytes| History::decode(&bytes));
    history.unwrap_or_else(|| {
        // Illisible : on le met de côté au lieu de l'écraser.
        let _ = fs::rename(&path, path.with_extension("illisible"));
        History::new()
    })
}

/// Enregistre le résultat de `History::encode`.
pub fn save_history(bytes: &[u8]) -> bool {
    crypt(bytes, true).is_some_and(|bytes| write(HISTORY_FILE, &bytes))
}

/// Chiffre ou déchiffre avec la clé du compte Windows.
fn crypt(bytes: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        let done = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), flags, &mut output)
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                flags,
                &mut output,
            )
        };
        if done == 0 || output.pbData.is_null() {
            return None;
        }
        let result = slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_hides_and_restores_the_text() {
        let secret = b"texte personnel";
        let hidden = crypt(secret, true).unwrap();
        assert!(!hidden.windows(secret.len()).any(|part| part == secret));
        assert_eq!(crypt(&hidden, false).unwrap(), secret);
        assert!(crypt(b"abime", false).is_none());
    }
}

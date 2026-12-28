//! Ce que le menu et le HUD demandent tous les deux à Windows pour dessiner.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{COLORREF, HWND};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;

/// Une image en mémoire : on y dessine tout, puis on l'affiche d'un coup.
pub struct Bitmap {
    /// Pour écrire du texte dans l'image avec les fonctions de Windows.
    pub dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    data: *mut u32,
    width: i32,
    height: i32,
}

impl Bitmap {
    pub fn new(screen: HDC, width: i32, height: i32) -> Option<Self> {
        unsafe {
            let mut format: BITMAPINFO = zeroed();
            format.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // négatif : première ligne en haut
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut data = null_mut();
            let bitmap =
                CreateDIBSection(screen, &format, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            if bitmap.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(screen);
            let previous = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Self {
                dc,
                bitmap,
                previous,
                data: data.cast(),
                width,
                height,
            })
        }
    }

    /// Les pixels, au format 0xAARRGGBB.
    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            // Windows peut garder des dessins en attente : on les veut maintenant.
            GdiFlush();
            // Windows a réservé exactement width * height pixels de 32 bits.
            std::slice::from_raw_parts_mut(self.data, (self.width * self.height) as usize)
        }
    }

    pub fn copy_to(&self, screen: HDC) {
        unsafe {
            BitBlt(
                screen,
                0,
                0,
                self.width,
                self.height,
                self.dc,
                0,
                0,
                SRCCOPY,
            )
        };
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

pub fn create_font(name: &str, height: i32, weight: u32, quality: FONT_QUALITY) -> HFONT {
    let mut font: LOGFONTW = unsafe { zeroed() };
    font.lfHeight = -height; // négatif : hauteur des lettres, sans l'interligne
    font.lfWeight = weight as i32;
    font.lfQuality = quality;
    for (target, unit) in font.lfFaceName.iter_mut().take(31).zip(name.encode_utf16()) {
        *target = unit;
    }
    unsafe { CreateFontIndirectW(&font) }
}

/// Windows range les couleurs de texte dans l'ordre inverse (bleu, vert, rouge).
pub fn to_colorref(color: u32) -> COLORREF {
    let [_, red, green, blue] = color.to_be_bytes();
    u32::from_be_bytes([0, blue, green, red])
}

pub fn set_window_attribute(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute as u32,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        )
    };
}

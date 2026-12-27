//! Un menu moderne (coins arrondis, thème clair ou sombre) dessiné par nos soins,
//! car le menu classique de Windows ne se personnalise presque pas.
//!
//! Ce module ne sait pas à quoi servent les lignes : il les affiche et envoie
//! à la fenêtre principale le numéro de celle qui est choisie.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::canvas::{Canvas, Shape};
use super::to_wide;

// ---------- Ce que le menu contient ----------

pub enum Entry {
    Separator,
    Item(Item),
}

pub struct Item {
    pub id: usize,
    pub label: &'static str,
    pub left: Left,
    pub right: Right,
    pub enabled: bool,
}

/// À gauche du texte.
pub enum Left {
    /// Un symbole de la police "Segoe MDL2 Assets", fournie avec Windows.
    Icon(char),
    /// Un choix parmi plusieurs : `Some(couleur)` s'il est sélectionné.
    Radio(Option<u32>),
}

/// À droite du texte.
pub enum Right {
    Nothing,
    Switch(bool),
    Text(String),
}

// ---------- Apparence (tailles en pixels pour un écran à 100 %) ----------

const PADDING: i32 = 5;
const ROW_HEIGHT: i32 = 34;
const SEPARATOR_HEIGHT: i32 = 9;
/// Largeur réservée au symbole de gauche.
const LEFT_WIDTH: i32 = 38;
/// Largeur réservée à l'interrupteur ou au nombre de droite.
const RIGHT_WIDTH: i32 = 60;
const ROW_RADIUS: i32 = 5;
const SWITCH_ON: u32 = 0xFF28_78C8;
const WHITE: u32 = 0xFFFF_FFFF;

struct Theme {
    light: bool,
    background: u32,
    hover: u32,
    text: u32,
    /// Symboles, nombres et contours.
    subtle: u32,
    disabled: u32,
    separator: u32,
}

const LIGHT: Theme = Theme {
    light: true,
    background: 0xFFF9_F9F9,
    hover: 0xFFEB_EBEB,
    text: 0xFF1B_1B1B,
    subtle: 0xFF66_6666,
    disabled: 0xFFA8_A8A8,
    separator: 0xFFE3_E3E3,
};

const DARK: Theme = Theme {
    light: false,
    background: 0xFF2C_2C2C,
    hover: 0xFF3D_3D3D,
    text: 0xFFFF_FFFF,
    subtle: 0xFFB4_B4B4,
    disabled: 0xFF75_7575,
    separator: 0xFF45_4545,
};

// ---------- Le menu ouvert ----------

struct Menu {
    owner: HWND,
    /// Message à envoyer à `owner` quand une ligne est choisie.
    message: u32,
    entries: Vec<Entry>,
    /// Ligne sous la souris, ou choisie avec les flèches.
    selected: Option<usize>,
    dpi: i32,
    width: i32,
    theme: Theme,
    text_font: HFONT,
    icon_font: HFONT,
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

impl Menu {
    /// Adapte une taille à la mise à l'échelle de l'écran.
    fn px(&self, size: i32) -> i32 {
        size * self.dpi / 96
    }

    fn entry_height(&self, entry: &Entry) -> i32 {
        self.px(match entry {
            Entry::Separator => SEPARATOR_HEIGHT,
            Entry::Item(_) => ROW_HEIGHT,
        })
    }

    fn height(&self) -> i32 {
        let entries: i32 = self.entries.iter().map(|e| self.entry_height(e)).sum();
        entries + 2 * self.px(PADDING)
    }

    /// Chaque ligne avec sa position verticale.
    fn rows(&self) -> impl Iterator<Item = (usize, i32, &Entry)> {
        let mut next = self.px(PADDING);
        self.entries.iter().enumerate().map(move |(index, entry)| {
            let top = next;
            next += self.entry_height(entry);
            (index, top, entry)
        })
    }

    fn is_selectable(&self, index: usize) -> bool {
        matches!(&self.entries[index], Entry::Item(item) if item.enabled)
    }

    /// La ligne située à cette hauteur, si on peut la choisir.
    fn row_at(&self, y: i32) -> Option<usize> {
        self.rows()
            .find(|(_, top, entry)| (*top..top + self.entry_height(entry)).contains(&y))
            .map(|(index, ..)| index)
            .filter(|&index| self.is_selectable(index))
    }

    /// La ligne suivante (`step` = 1) ou précédente (`step` = -1), en boucle.
    fn neighbour(&self, step: isize) -> Option<usize> {
        let count = self.entries.len() as isize;
        let start = match self.selected {
            Some(index) => index as isize,
            None if step > 0 => -1,
            None => count,
        };
        (1..=count)
            .map(|i| (start + i * step).rem_euclid(count) as usize)
            .find(|&index| self.is_selectable(index))
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.text_font);
            DeleteObject(self.icon_font);
        }
    }
}

/// Ouvre le menu près de la souris. Quand une ligne est choisie, `owner` reçoit
/// `message` avec le numéro de la ligne dans `wparam`.
pub fn show(owner: HWND, message: u32, entries: Vec<Entry>) {
    close();

    let class_name = to_wide("rustyClipboad.menu");
    unsafe {
        let mut mouse = POINT { x: 0, y: 0 };
        GetCursorPos(&mut mouse);
        let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
        let (mut dpi, mut dpi_y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let dpi = dpi as i32;

        let mut menu = Menu {
            owner,
            message,
            entries,
            selected: None,
            dpi,
            width: 0,
            theme: if uses_light_theme() { LIGHT } else { DARK },
            text_font: create_font("Segoe UI", 14 * dpi / 96),
            icon_font: create_font("Segoe MDL2 Assets", 15 * dpi / 96),
        };
        menu.width = menu.px(2 * PADDING + LEFT_WIDTH + RIGHT_WIDTH) + widest_label(&menu);
        let (width, height) = (menu.width, menu.height());
        let light = menu.theme.light;
        let margin = menu.px(8);

        // On reste dans l'écran, au-dessus de la barre des tâches.
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        GetMonitorInfoW(monitor, &mut info);
        let x = place(mouse.x, width, info.rcWork.left, info.rcWork.right, margin);
        let y = place(mouse.y, height, info.rcWork.top, info.rcWork.bottom, margin);

        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class_name.as_ptr(),
            ..zeroed()
        };
        // Sans effet si la classe existe déjà (deuxième ouverture du menu).
        RegisterClassW(&class);
        MENU.set(Some(menu));
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_name.as_ptr(),
            null(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            MENU.set(None);
            return;
        }

        // Windows 11 arrondit la fenêtre et ajoute l'ombre. Windows 10 ignore
        // cette demande : le menu y a simplement des coins droits.
        set_window_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set_window_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(!light));

        ShowWindow(hwnd, SW_SHOW);
        // Avoir le focus permet d'utiliser le clavier, et de se fermer en le perdant.
        SetForegroundWindow(hwnd);
    }
}

/// Ferme le menu s'il est ouvert.
fn close() {
    unsafe {
        let hwnd = FindWindowW(to_wide("rustyClipboad.menu").as_ptr(), null());
        if !hwnd.is_null() {
            DestroyWindow(hwnd);
        }
    }
}

/// Position sur un axe : à partir de la souris, ou de l'autre côté si ça déborde.
fn place(mouse: i32, size: i32, start: i32, end: i32, margin: i32) -> i32 {
    let position = if mouse + size + margin > end {
        mouse - size
    } else {
        mouse
    };
    position.min(end - margin - size).max(start + margin)
}

unsafe fn set_window_attribute(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute as u32,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        )
    };
}

/// Le thème choisi dans Paramètres > Personnalisation > Couleurs.
fn uses_light_theme() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    // Si la lecture échoue, `value` reste à 1 : thème clair.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            to_wide("SystemUsesLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    value != 0
}

fn create_font(name: &str, height: i32) -> HFONT {
    let mut font: LOGFONTW = unsafe { zeroed() };
    font.lfHeight = -height; // négatif : hauteur des lettres, sans l'interligne
    font.lfWeight = FW_NORMAL as i32;
    font.lfQuality = CLEARTYPE_QUALITY;
    for (target, unit) in font.lfFaceName.iter_mut().take(31).zip(name.encode_utf16()) {
        *target = unit;
    }
    unsafe { CreateFontIndirectW(&font) }
}

fn widest_label(menu: &Menu) -> i32 {
    unsafe {
        let dc = GetDC(null_mut());
        let previous = SelectObject(dc, menu.text_font);
        let widest = menu
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item.label),
                Entry::Separator => None,
            })
            .map(|label| {
                let text: Vec<u16> = label.encode_utf16().collect();
                let mut size = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
                size.cx
            })
            .max();
        SelectObject(dc, previous);
        ReleaseDC(null_mut(), dc);
        widest.unwrap_or(0)
    }
}

// ---------- Les événements ----------

unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1, // `paint` redessine tout : évite un clignotement
        WM_MOUSEMOVE => {
            select(hwnd, |menu| menu.row_at(mouse_y(lparam)));
            // Demande à recevoir WM_MOUSELEAVE quand la souris sortira.
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut track) };
        }
        WM_MOUSELEAVE => select(hwnd, |_| None),
        WM_LBUTTONUP | WM_RBUTTONUP => {
            select(hwnd, |menu| menu.row_at(mouse_y(lparam)));
            choose(hwnd);
        }
        WM_KEYDOWN => match wparam as u16 {
            VK_DOWN => select(hwnd, |menu| menu.neighbour(1)),
            VK_UP => select(hwnd, |menu| menu.neighbour(-1)),
            VK_RETURN | VK_SPACE => choose(hwnd),
            VK_ESCAPE => request_close(hwnd),
            _ => {}
        },
        // Clic ailleurs : le menu perd le focus et se ferme.
        WM_ACTIVATE if wparam as u32 & 0xFFFF == WA_INACTIVE => request_close(hwnd),
        WM_NCDESTROY => MENU.set(None),
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

/// La position verticale de la souris est dans la moitié haute de `lparam`.
fn mouse_y(lparam: LPARAM) -> i32 {
    i32::from((lparam >> 16) as i16)
}

/// Demande la fermeture (WM_CLOSE détruit la fenêtre une fois l'événement traité).
fn request_close(hwnd: HWND) {
    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
}

/// Change la ligne sélectionnée et redessine si besoin.
fn select(hwnd: HWND, find: impl FnOnce(&Menu) -> Option<usize>) {
    let changed = MENU.with_borrow_mut(|menu| {
        let Some(menu) = menu else { return false };
        let selected = find(menu);
        let changed = selected != menu.selected;
        menu.selected = selected;
        changed
    });
    if changed {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

/// Valide la ligne sélectionnée : prévient la fenêtre principale et se ferme.
fn choose(hwnd: HWND) {
    let choice = MENU.with_borrow(|menu| {
        let menu = menu.as_ref()?;
        match &menu.entries[menu.selected?] {
            Entry::Item(item) => Some((menu.owner, menu.message, item.id)),
            Entry::Separator => None,
        }
    });
    if let Some((owner, message, id)) = choice {
        unsafe {
            // On ferme d'abord : le focus revient à l'application précédente.
            DestroyWindow(hwnd);
            PostMessageW(owner, message, id, 0);
        }
    }
}

// ---------- Le dessin ----------

fn paint(hwnd: HWND) {
    unsafe {
        let mut info: PAINTSTRUCT = zeroed();
        let screen = BeginPaint(hwnd, &mut info);
        MENU.with_borrow(|menu| {
            if let Some(menu) = menu {
                draw(menu, screen);
            }
        });
        EndPaint(hwnd, &info);
    }
}

/// Dessine dans une image en mémoire, puis la copie d'un coup à l'écran.
unsafe fn draw(menu: &Menu, screen: HDC) {
    let (width, height) = (menu.width, menu.height());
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
        let bitmap = CreateDIBSection(screen, &format, DIB_RGB_COLORS, &mut data, null_mut(), 0);
        if bitmap.is_null() {
            return;
        }

        // Windows a réservé exactement width * height pixels de 32 bits.
        let pixels = std::slice::from_raw_parts_mut(data.cast(), (width * height) as usize);
        draw_shapes(menu, pixels);

        let memory = CreateCompatibleDC(screen);
        let previous_bitmap = SelectObject(memory, bitmap);
        let previous_font = SelectObject(memory, menu.text_font);
        SetBkMode(memory, TRANSPARENT as i32);
        draw_texts(menu, memory);
        BitBlt(screen, 0, 0, width, height, memory, 0, 0, SRCCOPY);

        SelectObject(memory, previous_font);
        SelectObject(memory, previous_bitmap);
        DeleteDC(memory);
        DeleteObject(bitmap);
    }
}

/// Fond, survol, traits, ronds et interrupteur.
fn draw_shapes(menu: &Menu, pixels: &mut [u32]) {
    let theme = &menu.theme;
    let scale = menu.dpi as f32 / 96.0;
    let padding = menu.px(PADDING) as f32;
    let width = menu.width as f32;

    pixels.fill(theme.background);
    let mut canvas = Canvas {
        pixels,
        width: menu.width as usize,
    };
    // Un rond ou une pilule, défini par son centre.
    let pill = |center_x: f32, center_y: f32, width: f32, height: f32| Shape {
        x: center_x - width * scale / 2.0,
        y: center_y - height * scale / 2.0,
        width: width * scale,
        height: height * scale,
        radius: height * scale / 2.0,
    };

    for (index, top, entry) in menu.rows() {
        let height = menu.entry_height(entry);
        let middle = top as f32 + height as f32 / 2.0;

        let Entry::Item(item) = entry else {
            let line = Shape {
                x: 0.0,
                y: (top + height / 2) as f32,
                width,
                height: scale.floor().max(1.0),
                radius: 0.0,
            };
            canvas.fill(line, theme.separator);
            continue;
        };

        let is_selected = menu.selected == Some(index);
        let row_color = if is_selected {
            theme.hover
        } else {
            theme.background
        };
        if is_selected {
            let row = Shape {
                x: padding,
                y: top as f32 + scale,
                width: width - 2.0 * padding,
                height: height as f32 - 2.0 * scale,
                radius: menu.px(ROW_RADIUS) as f32,
            };
            canvas.fill(row, row_color);
        }

        if let Left::Radio(selected) = item.left {
            let x = padding + menu.px(LEFT_WIDTH) as f32 / 2.0;
            canvas.fill(
                pill(x, middle, 16.0, 16.0),
                selected.unwrap_or(theme.subtle),
            );
            match selected {
                Some(_) => canvas.fill(pill(x, middle, 6.0, 6.0), WHITE),
                None => canvas.fill(pill(x, middle, 13.5, 13.5), row_color),
            }
        }

        if let Right::Switch(on) = item.right {
            let x = width - padding - 28.0 * scale;
            if on {
                canvas.fill(pill(x, middle, 36.0, 18.0), SWITCH_ON);
                canvas.fill(pill(x + 9.0 * scale, middle, 12.0, 12.0), WHITE);
            } else {
                canvas.fill(pill(x, middle, 36.0, 18.0), theme.subtle);
                canvas.fill(pill(x, middle, 33.5, 15.5), row_color);
                canvas.fill(pill(x - 9.0 * scale, middle, 10.0, 10.0), theme.subtle);
            }
        }
    }
}

unsafe fn draw_texts(menu: &Menu, dc: HDC) {
    let theme = &menu.theme;
    let padding = menu.px(PADDING);
    let text_left = padding + menu.px(LEFT_WIDTH);
    let text_right = menu.width - padding - menu.px(12);

    for (_, top, entry) in menu.rows() {
        let Entry::Item(item) = entry else { continue };
        let bottom = top + menu.entry_height(entry);
        let color = |normal| {
            if item.enabled { normal } else { theme.disabled }
        };
        let write = |text: &str, left, right, color, align| unsafe {
            let text: Vec<u16> = text.encode_utf16().collect();
            let mut area = RECT {
                left,
                top,
                right,
                bottom,
            };
            SetTextColor(dc, to_colorref(color));
            let options = align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut area, options);
        };

        write(
            item.label,
            text_left,
            text_right,
            color(theme.text),
            DT_LEFT,
        );
        if let Right::Text(text) = &item.right {
            write(text, text_left, text_right, color(theme.subtle), DT_RIGHT);
        }
        if let Left::Icon(symbol) = item.left {
            unsafe { SelectObject(dc, menu.icon_font) };
            let symbol = symbol.to_string();
            write(&symbol, padding, text_left, color(theme.subtle), DT_CENTER);
            unsafe { SelectObject(dc, menu.text_font) };
        }
    }
}

/// Windows range les couleurs de texte dans l'ordre inverse (bleu, vert, rouge).
fn to_colorref(color: u32) -> COLORREF {
    let [_, red, green, blue] = color.to_be_bytes();
    u32::from_be_bytes([0, blue, green, red])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(enabled: bool) -> Entry {
        Entry::Item(Item {
            id: 1,
            label: "",
            left: Left::Radio(None),
            right: Right::Nothing,
            enabled,
        })
    }

    fn menu() -> Menu {
        Menu {
            owner: null_mut(),
            message: 0,
            entries: vec![item(true), Entry::Separator, item(false), item(true)],
            selected: None,
            dpi: 96,
            width: 200,
            theme: LIGHT,
            text_font: null_mut(),
            icon_font: null_mut(),
        }
    }

    #[test]
    fn arrows_skip_separators_and_disabled_rows() {
        let mut menu = menu();
        assert_eq!(menu.neighbour(1), Some(0));
        assert_eq!(menu.neighbour(-1), Some(3));
        menu.selected = Some(0);
        assert_eq!(menu.neighbour(1), Some(3));
        menu.selected = Some(3);
        assert_eq!(menu.neighbour(1), Some(0));
    }

    #[test]
    fn mouse_finds_only_selectable_rows() {
        let menu = menu();
        let below_first = PADDING + ROW_HEIGHT;
        assert_eq!(menu.row_at(0), None);
        assert_eq!(menu.row_at(PADDING), Some(0));
        assert_eq!(menu.row_at(below_first + 2), None); // le trait
        assert_eq!(menu.row_at(below_first + SEPARATOR_HEIGHT), None); // désactivée
        assert_eq!(menu.row_at(menu.height() - PADDING - 1), Some(3));
    }

    #[test]
    fn menu_stays_on_screen() {
        assert_eq!(place(100, 200, 0, 1000, 8), 100);
        assert_eq!(place(990, 200, 0, 1000, 8), 790);
        assert_eq!(place(1040, 200, 0, 1000, 8), 792); // souris sur la barre des tâches
        assert_eq!(place(0, 200, 0, 1000, 8), 8);
    }
}

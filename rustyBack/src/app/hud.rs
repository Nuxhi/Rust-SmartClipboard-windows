//! Le HUD : un petit panneau flottant qui montre les textes en attente, avec en
//! orange celui que le prochain Ctrl+V va coller.
//!
//! Il ne prend jamais le focus : sinon, Ctrl+V collerait dans le HUD au lieu de
//! l'application en cours. Il n'est redessiné que lorsque la liste change, et
//! il est détruit quand on le cache : il ne coûte alors plus rien.

use std::cell::{Cell, RefCell};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::canvas::{Canvas, Shape};
use super::clipboard_manager::Upcoming;
use super::gdi::{self, Bitmap};
use super::protocol::Reader;
use super::queue::PasteOrder;
use super::to_wide;

/// Nombre de textes affichés. Les suivants sont seulement comptés dans le titre.
pub const MAX_ROWS: usize = 5;

// ---------- Apparence (tailles en pixels pour un écran à 100 %) ----------

const WIDTH: i32 = 300;
const PADDING: i32 = 8;
const TITLE_HEIGHT: i32 = 28;
const ROW_HEIGHT: i32 = 34;
const RADIUS: i32 = 14;
/// Le même centre que les coins du panneau.
const ROW_RADIUS: i32 = RADIUS - PADDING;
/// Largeur réservée au numéro, à gauche du texte.
const NUMBER_WIDTH: i32 = 28;
/// Distance aux bords de l'écran, tant que le HUD n'a pas été déplacé.
const MARGIN: i32 = 16;

/// Sombre et transparent : on devine ce qu'il y a derrière sans que cela gêne
/// la lecture. (Le flou de Windows n'est pas utilisable : quand le système le
/// refuse, le fond devient opaque, et rien ne permet de le savoir.)
const BACKGROUND: u32 = 0xE014_1211;
const BORDER: u32 = 0x30FF_FFFF;
const TEXT: u32 = 0xFFF3_EFED;
const SUBTLE: u32 = 0xFFB9_B0AA;
const ORANGE: u32 = 0xFFF0_814F;
const ON_ORANGE: u32 = 0xFF21_1D1B;

// ---------- La position, gardée d'une fois sur l'autre ----------

/// Le bord gauche, et le bord haut ou bas : en bas de l'écran, c'est le bord du
/// bas qui reste fixe quand la liste s'allonge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Position {
    x: i32,
    y: i32,
    from_bottom: bool,
}

/// Ce qui est enregistré dans un fichier (voir `storage`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Saved {
    pub visible: bool,
    /// `None` : jamais déplacé.
    position: Option<Position>,
}

impl Saved {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![self.visible.into()];
        if let Some(position) = self.position {
            bytes.push(position.from_bottom.into());
            bytes.extend(position.x.to_le_bytes());
            bytes.extend(position.y.to_le_bytes());
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let visible = reader.u8()? != 0;
        let mut position = || {
            Some(Position {
                from_bottom: reader.u8()? != 0,
                x: reader.u32()? as i32,
                y: reader.u32()? as i32,
            })
        };
        Some(Self {
            visible,
            position: position(),
        })
    }
}

// ---------- Le HUD affiché ----------

struct Hud {
    hwnd: HWND,
    owner: HWND,
    /// Message à envoyer à `owner` quand le HUD a été déplacé.
    message: u32,
    content: Upcoming,
    /// Pendant un déplacement : l'endroit du HUD attrapé par la souris.
    grab: Option<POINT>,
}

// Même règle que dans `clipboard_manager` : ne pas appeler Windows pendant qu'on
// emprunte `HUD`, car Windows peut rappeler `on_message` aussitôt.
thread_local! {
    static HUD: RefCell<Option<Hud>> = const { RefCell::new(None) };
    static POSITION: Cell<Option<Position>> = const { Cell::new(None) };
}

/// Reprend la position enregistrée. Le HUD n'est pas encore affiché.
pub fn restore(saved: Saved) {
    POSITION.set(saved.position);
}

/// Ce qu'il faut enregistrer.
pub fn saved() -> Saved {
    Saved {
        visible: is_visible(),
        position: POSITION.get(),
    }
}

pub fn is_visible() -> bool {
    HUD.with_borrow(|hud| hud.is_some())
}

/// Affiche le HUD. Quand il sera déplacé, `owner` recevra `message`.
pub fn show(owner: HWND, message: u32, content: Upcoming) {
    hide();

    let class_name = to_wide("rustyClipboad.hud");
    let hwnd = unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class_name.as_ptr(),
            ..zeroed()
        };
        // Sans effet si la classe existe déjà (deuxième affichage).
        RegisterClassW(&class);
        CreateWindowExW(
            // LAYERED : transparent. NOACTIVATE : ne prend jamais le focus.
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    HUD.set(Some(Hud {
        hwnd,
        owner,
        message,
        content,
        grab: None,
    }));
    render(hwnd, None);
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
}

pub fn hide() {
    if let Some(hwnd) = window() {
        unsafe { DestroyWindow(hwnd) }; // `on_message` vide alors `HUD`
    }
}

/// La liste a peut-être changé : redessine le HUD, s'il est affiché.
pub fn update(content: Upcoming) {
    let changed = HUD.with_borrow_mut(|hud| {
        let hud = hud.as_mut()?;
        let changed = hud.content != content;
        hud.content = content;
        changed.then_some(hud.hwnd)
    });
    if let Some(hwnd) = changed {
        render(hwnd, None);
    }
}

fn window() -> Option<HWND> {
    HUD.with_borrow(|hud| hud.as_ref().map(|hud| hud.hwnd))
}

// ---------- Taille et position ----------

fn height(content: &Upcoming) -> i32 {
    2 * PADDING + TITLE_HEIGHT + content.texts.len().max(1) as i32 * ROW_HEIGHT
}

/// Dessine le HUD et le met en place, d'un seul coup : rien ne clignote. Sans
/// `monitor`, c'est l'écran où il a été laissé la dernière fois.
fn render(hwnd: HWND, monitor: Option<HMONITOR>) {
    let position = POSITION.get();
    let (mut dpi, mut dpi_y) = (96, 96);
    let area = unsafe {
        let monitor = monitor.unwrap_or_else(|| match position {
            Some(Position { x, y, from_bottom }) => {
                let y = y - i32::from(from_bottom); // le bord du bas est juste en dehors
                MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)
            }
            None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
        });
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        work_area(monitor)
    };
    let dpi = dpi as i32;
    let Some((image, size)) = HUD.with_borrow(|hud| draw(&hud.as_ref()?.content, dpi)) else {
        return;
    };
    let corner = fit(position, size, &area, MARGIN * dpi / 96);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8, // l'opacité de chaque pixel
    };
    let origin = POINT { x: 0, y: 0 };
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &corner,
            &size,
            image.dc,
            &origin,
            0,
            &blend,
            ULW_ALPHA,
        )
    };
}

/// Le coin en haut à gauche du HUD, pour qu'il ne sorte pas de `area`.
fn fit(position: Option<Position>, size: SIZE, area: &RECT, margin: i32) -> POINT {
    let (x, y) = match position {
        // En bas à droite, au-dessus de l'horloge.
        None => (
            area.right - margin - size.cx,
            area.bottom - margin - size.cy,
        ),
        Some(p) if p.from_bottom => (p.x, p.y - size.cy),
        Some(p) => (p.x, p.y),
    };
    POINT {
        x: x.min(area.right - size.cx).max(area.left),
        y: y.min(area.bottom - size.cy).max(area.top),
    }
}

/// L'écran sans la barre des tâches.
fn work_area(monitor: HMONITOR) -> RECT {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        GetMonitorInfoW(monitor, &mut info);
        info.rcWork
    }
}

/// Retient l'endroit où se trouve le HUD.
fn remember_position(hwnd: HWND) {
    let (window, area) = unsafe {
        let mut window: RECT = zeroed();
        GetWindowRect(hwnd, &mut window);
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        (window, work_area(monitor))
    };
    let from_bottom = window.top + window.bottom > area.top + area.bottom;
    POSITION.set(Some(Position {
        x: window.left,
        y: if from_bottom {
            window.bottom
        } else {
            window.top
        },
        from_bottom,
    }));
}

// ---------- Les événements ----------

unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => start_drag(hwnd, lparam),
        WM_MOUSEMOVE => drag(hwnd),
        WM_LBUTTONUP => {
            unsafe { ReleaseCapture() };
        }
        // Bouton relâché, ou souris reprise par Windows.
        WM_CAPTURECHANGED => end_drag(hwnd),
        // L'écran, sa mise à l'échelle ou la barre des tâches a changé.
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE if !is_dragged() => {
            render(hwnd, None);
        }
        WM_NCDESTROY => HUD.set(None),
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

fn is_dragged() -> bool {
    HUD.with_borrow(|hud| hud.as_ref().is_some_and(|hud| hud.grab.is_some()))
}

fn start_drag(hwnd: HWND, lparam: LPARAM) {
    let grab = POINT {
        x: i32::from(lparam as i16),
        y: i32::from((lparam >> 16) as i16),
    };
    HUD.with_borrow_mut(|hud| {
        if let Some(hud) = hud {
            hud.grab = Some(grab);
        }
    });
    unsafe { SetCapture(hwnd) }; // suit la souris même si elle sort du HUD
}

fn drag(hwnd: HWND) {
    let Some(grab) = HUD.with_borrow(|hud| hud.as_ref()?.grab) else {
        return;
    };
    unsafe {
        let mut mouse = POINT { x: 0, y: 0 };
        GetCursorPos(&mut mouse);
        SetWindowPos(
            hwnd,
            null_mut(),
            mouse.x - grab.x,
            mouse.y - grab.y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    remember_position(hwnd);
}

fn end_drag(hwnd: HWND) {
    let Some((owner, message)) = HUD.with_borrow_mut(|hud| {
        let hud = hud.as_mut()?;
        hud.grab.take().map(|_| (hud.owner, hud.message))
    }) else {
        return;
    };
    // Le nouvel écran peut avoir une autre mise à l'échelle.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    render(hwnd, Some(monitor));
    remember_position(hwnd);
    unsafe { PostMessageW(owner, message, 0, 0) };
}

// ---------- Le dessin ----------

/// Un texte à écrire, dans une zone en pixels.
struct Label {
    text: String,
    area: RECT,
    color: u32,
    align: DRAW_TEXT_FORMAT,
    small: bool,
}

fn title(content: &Upcoming) -> String {
    if !content.enabled {
        "Désactivé".into()
    } else if content.holds_other {
        "Ctrl+V : autre contenu copié".into()
    } else {
        format!("{} en attente", content.count)
    }
}

/// Vrai si le prochain Ctrl+V colle le premier texte de la liste.
fn has_next(content: &Upcoming) -> bool {
    content.enabled && !content.holds_other && !content.texts.is_empty()
}

fn labels(content: &Upcoming, dpi: i32) -> Vec<Label> {
    let px = |size: i32| size * dpi / 96;
    let row = |top: i32, height: i32, left: i32, right: i32| RECT {
        left: px(PADDING + left),
        top: px(top),
        right: px(WIDTH - PADDING - right),
        bottom: px(top + height),
    };
    let order = match content.order {
        PasteOrder::OldestFirst => "1 2 3",
        PasteOrder::NewestFirst => "3 2 1",
    };
    let label = |text: &str, area, color, align, small| Label {
        text: text.to_string(),
        area,
        color,
        align,
        small,
    };
    let title_area = row(PADDING, TITLE_HEIGHT, 10, 10);
    let mut labels = vec![
        label(&title(content), title_area, SUBTLE, DT_LEFT, true),
        label(order, title_area, SUBTLE, DT_RIGHT, true),
    ];

    let first_row = PADDING + TITLE_HEIGHT;
    if content.texts.is_empty() {
        let area = row(first_row, ROW_HEIGHT, 10, 10);
        labels.push(label(
            "Copie un texte pour commencer",
            area,
            TEXT,
            DT_LEFT,
            false,
        ));
    }
    for (index, text) in content.texts.iter().enumerate() {
        let top = first_row + index as i32 * ROW_HEIGHT;
        let is_next = index == 0 && has_next(content);
        let number_area = row(top, ROW_HEIGHT, 0, WIDTH - 2 * PADDING - NUMBER_WIDTH);
        let text_area = row(top, ROW_HEIGHT, NUMBER_WIDTH, 10);
        let (number_color, color) = if is_next {
            (ON_ORANGE, ON_ORANGE)
        } else {
            (SUBTLE, TEXT)
        };
        let text = if text.is_empty() { "(espaces)" } else { text };
        let number = (index + 1).to_string();
        labels.push(label(&number, number_area, number_color, DT_CENTER, true));
        labels.push(label(text, text_area, color, DT_LEFT, false));
    }
    labels
}

fn draw(content: &Upcoming, dpi: i32) -> Option<(Bitmap, SIZE)> {
    let px = |size: i32| size * dpi / 96;
    let size = SIZE {
        cx: px(WIDTH),
        cy: px(height(content)),
    };
    let mut image = Bitmap::new(null_mut(), size.cx, size.cy)?;

    // Les fonctions de texte de Windows ne connaissent pas la transparence. On
    // écrit donc d'abord en blanc sur noir, et on s'en sert comme d'un pochoir.
    let labels = labels(content, dpi);
    write_texts(&labels, image.dc, dpi);
    let pixels = image.pixels();
    let mask: Vec<u8> = pixels.iter().map(|&pixel| pixel as u8).collect();

    pixels.fill(0);
    let mut canvas = Canvas {
        pixels,
        width: size.cx as usize,
    };
    let shape = |left: i32, top: i32, right: i32, bottom: i32, radius: i32| Shape {
        x: left as f32,
        y: top as f32,
        width: (right - left) as f32,
        height: (bottom - top) as f32,
        radius: radius as f32,
    };
    let panel = shape(0, 0, size.cx, size.cy, px(RADIUS));
    canvas.fill(panel, BACKGROUND);
    canvas.stroke(panel, px(1) as f32, BORDER);
    if has_next(content) {
        let top = PADDING + TITLE_HEIGHT;
        let (left, right) = (px(PADDING), px(WIDTH - PADDING));
        let row = shape(left, px(top), right, px(top + ROW_HEIGHT), px(ROW_RADIUS));
        canvas.fill(row, ORANGE);
    }
    for Label { area, color, .. } in &labels {
        let area = shape(area.left, area.top, area.right, area.bottom, 0);
        canvas.fill_mask(&mask, area, *color);
    }
    canvas.premultiply();
    Some((image, size))
}

fn write_texts(labels: &[Label], dc: HDC, dpi: i32) {
    let font = |size: i32, weight| {
        gdi::create_font("Segoe UI", size * dpi / 96, weight, ANTIALIASED_QUALITY)
    };
    let (normal, small) = (font(14, FW_NORMAL), font(12, FW_SEMIBOLD));
    unsafe {
        let previous = SelectObject(dc, normal);
        SetTextColor(dc, gdi::to_colorref(0xFFFF_FFFF));
        for label in labels {
            SelectObject(dc, if label.small { small } else { normal });
            let text: Vec<u16> = label.text.encode_utf16().collect();
            let mut area = label.area;
            let options = label.align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut area, options);
        }
        SelectObject(dc, previous);
        DeleteObject(normal);
        DeleteObject(small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RECT = RECT {
        left: 0,
        top: 0,
        right: 1000,
        bottom: 800,
    };

    fn content(texts: &[&str]) -> Upcoming {
        Upcoming {
            enabled: true,
            holds_other: false,
            order: PasteOrder::OldestFirst,
            count: texts.len(),
            texts: texts.iter().map(|text| text.to_string()).collect(),
        }
    }

    fn corner(position: Option<Position>, height: i32) -> (i32, i32) {
        let point = fit(
            position,
            SIZE {
                cx: 300,
                cy: height,
            },
            &AREA,
            16,
        );
        (point.x, point.y)
    }

    #[test]
    fn hud_starts_above_the_clock() {
        assert_eq!(corner(None, 100), (684, 684));
    }

    #[test]
    fn at_the_bottom_the_list_grows_upwards() {
        let bottom = Some(Position {
            x: 50,
            y: 700,
            from_bottom: true,
        });
        assert_eq!(corner(bottom, 100), (50, 600));
        assert_eq!(corner(bottom, 200), (50, 500));
        let top = Some(Position {
            x: 50,
            y: 100,
            from_bottom: false,
        });
        assert_eq!(corner(top, 100), (50, 100));
        assert_eq!(corner(top, 200), (50, 100));
    }

    #[test]
    fn hud_stays_on_screen() {
        let position = |x, y| {
            Some(Position {
                x,
                y,
                from_bottom: false,
            })
        };
        assert_eq!(corner(position(-80, -80), 100), (0, 0));
        assert_eq!(corner(position(5000, 5000), 100), (700, 700));
    }

    #[test]
    fn saved_state_survives_encoding() {
        let moved = Saved {
            visible: true,
            position: Some(Position {
                x: -1200, // un écran à gauche de l'écran principal
                y: 640,
                from_bottom: true,
            }),
        };
        for saved in [Saved::default(), moved] {
            assert_eq!(Saved::decode(&saved.encode()), Some(saved));
        }
        assert_eq!(Saved::decode(&[]), None);
    }

    #[test]
    fn only_the_next_text_is_orange() {
        let orange_rows = |content: &Upcoming| {
            let labels = labels(content, 96);
            let is_orange = |label: &&Label| label.color == ON_ORANGE && !label.small;
            labels
                .iter()
                .filter(is_orange)
                .map(|label| label.text.clone())
                .collect::<Vec<_>>()
        };
        let mut content = content(&["un", "deux"]);
        assert_eq!(orange_rows(&content), ["un"]);

        // Ctrl+V ne collera pas « un » : rien ne doit être en orange.
        content.holds_other = true;
        assert!(orange_rows(&content).is_empty());
        content.holds_other = false;
        content.enabled = false;
        assert!(orange_rows(&content).is_empty());
    }

    #[test]
    fn background_is_transparent_and_the_next_row_opaque() {
        let (mut image, size) = draw(&content(&["un"]), 96).unwrap();
        let pixels = image.pixels();
        let at = |x: i32, y: i32| pixels[(y * size.cx + x) as usize];
        let row = PADDING + TITLE_HEIGHT + ROW_HEIGHT / 2;
        assert_eq!(at(0, 0), 0); // coin arrondi
        assert_eq!(at(size.cx / 2, 4) >> 24, BACKGROUND >> 24);
        assert_eq!(at(size.cx - PADDING - 4, row), ORANGE);
    }
}

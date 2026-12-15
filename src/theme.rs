//! The launcher's colours: Windows' light or dark app mode and the user's own accent colour, read from the user's
//! settings (read only, nothing is written), plus high-contrast mode. The colour math is here (and tested); the GUI
//! paints with the [`Palette`].
//!
//! Neutral colours follow Windows 11's own (Fluent) light and dark themes. Where Windows 11 apps use the accent
//! colour, so does the launcher: the main button (Play), a ticked checkbox and the focused text field. Like Windows,
//! dark mode uses a lighter shade of the accent (Light 2) and light mode a darker one (Dark 1), from the palette
//! Windows keeps for the user's accent, so text on it stays readable.

/// A colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// From `0xRRGGBB`.
    pub const fn hex(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// As a Win32 COLORREF (`0x00BBGGRR`).
    pub fn colorref(self) -> u32 {
        self.0 as u32 | (self.1 as u32) << 8 | (self.2 as u32) << 16
    }

    pub fn from_colorref(c: u32) -> Rgb {
        Rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8)
    }

    /// `t` of the way from `self` to `other` (0 = self, 1 = other).
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
        Rgb(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        let ch = |c: u8| {
            let c = c as f64 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(self.0) + 0.7152 * ch(self.1) + 0.0722 * ch(self.2)
    }
}

const BLACK: Rgb = Rgb(0, 0, 0);
const WHITE: Rgb = Rgb(255, 255, 255);

/// WCAG contrast ratio (1 to 21).
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Black or white, whichever reads better on `bg`.
pub fn readable_on(bg: Rgb) -> Rgb {
    if contrast(BLACK, bg) >= contrast(WHITE, bg) {
        BLACK
    } else {
        WHITE
    }
}

/// Windows' default accent (blue), for systems that don't say.
pub const DEFAULT_ACCENT: Rgb = Rgb::hex(0x0078D4);

/// The user's accent colour and its shades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// Light 1, Light 2, Light 3 (lighter and lighter).
    pub light: [Rgb; 3],
    pub base: Rgb,
    /// Dark 1, Dark 2, Dark 3 (darker and darker).
    pub dark: [Rgb; 3],
}

impl Accent {
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent\AccentPalette`: 8 RGBA entries, lightest
    /// first: Light 3, Light 2, Light 1, the accent, Dark 1, Dark 2, Dark 3, then one Windows doesn't use for this.
    pub fn from_palette(bytes: &[u8]) -> Option<Accent> {
        if bytes.len() < 28 {
            return None;
        }
        let c = |i: usize| Rgb(bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2]);
        Some(Accent { light: [c(2), c(1), c(0)], base: c(3), dark: [c(4), c(5), c(6)] })
    }

    /// Shades made by mixing with white and black, where Windows has no palette (older Windows, Wine).
    pub fn derived(base: Rgb) -> Accent {
        Accent {
            light: [base.mix(WHITE, 0.25), base.mix(WHITE, 0.5), base.mix(WHITE, 0.75)],
            base,
            dark: [base.mix(BLACK, 0.2), base.mix(BLACK, 0.45), base.mix(BLACK, 0.7)],
        }
    }
}

impl Default for Accent {
    fn default() -> Self {
        // Windows' own palette for the default blue.
        Accent { light: [Rgb::hex(0x0091F8), Rgb::hex(0x4CC2FF), Rgb::hex(0x99EBFF)], base: DEFAULT_ACCENT, dark: [Rgb::hex(0x0067C0), Rgb::hex(0x003E92), Rgb::hex(0x001A68)] }
    }
}

/// Every colour the window is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    /// Windows' high-contrast mode: colours are the system's, controls draw natively.
    pub high_contrast: bool,
    pub window: Rgb,
    pub text: Rgb,
    /// Explanations next to controls.
    pub text_secondary: Rgb,
    pub text_disabled: Rgb,
    /// Text fields and the log.
    pub field: Rgb,
    pub field_focused: Rgb,
    pub field_text: Rgb,
    pub field_border: Rgb,
    /// The bottom edge of a text field (Windows 11 draws it stronger).
    pub field_underline: Rgb,
    pub button: Rgb,
    pub button_hover: Rgb,
    pub button_pressed: Rgb,
    pub button_disabled: Rgb,
    pub button_border: Rgb,
    pub button_text: Rgb,
    /// The main button (Play), a ticked checkbox, the focused field's underline.
    pub accent: Rgb,
    pub accent_hover: Rgb,
    pub accent_pressed: Rgb,
    pub accent_disabled: Rgb,
    /// Text and check marks on the accent colour.
    pub on_accent: Rgb,
    pub on_accent_disabled: Rgb,
    /// The keyboard focus ring.
    pub focus: Rgb,
}

impl Palette {
    /// Windows 11 light or dark, with the user's accent.
    pub fn new(dark: bool, accent: &Accent) -> Palette {
        if dark {
            let window = Rgb::hex(0x202020);
            let acc = accent.light[1];
            Palette {
                dark,
                high_contrast: false,
                window,
                text: WHITE,
                text_secondary: Rgb::hex(0xC5C5C5),
                text_disabled: Rgb::hex(0x787878),
                field: Rgb::hex(0x2D2D2D),
                field_focused: Rgb::hex(0x1F1F1F),
                field_text: WHITE,
                field_border: Rgb::hex(0x3C3C3C),
                field_underline: Rgb::hex(0x8B8B8B),
                button: Rgb::hex(0x2D2D2D),
                button_hover: Rgb::hex(0x333333),
                button_pressed: Rgb::hex(0x282828),
                button_disabled: Rgb::hex(0x2A2A2A),
                button_border: Rgb::hex(0x3F3F3F),
                button_text: WHITE,
                accent: acc,
                accent_hover: acc.mix(window, 0.1),
                accent_pressed: acc.mix(window, 0.2),
                accent_disabled: Rgb::hex(0x434343),
                on_accent: readable_on(acc),
                on_accent_disabled: Rgb::hex(0xA7A7A7),
                focus: WHITE,
            }
        } else {
            let window = Rgb::hex(0xF3F3F3);
            let acc = accent.dark[0];
            Palette {
                dark,
                high_contrast: false,
                window,
                text: Rgb::hex(0x1B1B1B),
                text_secondary: Rgb::hex(0x5D5D5D),
                text_disabled: Rgb::hex(0x9D9D9D),
                field: Rgb::hex(0xFBFBFB),
                field_focused: WHITE,
                field_text: Rgb::hex(0x1B1B1B),
                field_border: Rgb::hex(0xD9D9D9),
                field_underline: Rgb::hex(0x8A8A8A),
                button: Rgb::hex(0xFBFBFB),
                button_hover: Rgb::hex(0xF6F6F6),
                button_pressed: Rgb::hex(0xF0F0F0),
                button_disabled: Rgb::hex(0xF5F5F5),
                button_border: Rgb::hex(0xD1D1D1),
                button_text: Rgb::hex(0x1B1B1B),
                accent: acc,
                accent_hover: acc.mix(window, 0.1),
                accent_pressed: acc.mix(window, 0.2),
                accent_disabled: Rgb::hex(0xBFBFBF),
                on_accent: readable_on(acc),
                on_accent_disabled: WHITE,
                focus: BLACK,
            }
        }
    }

    /// High-contrast mode: the system's colours (`sys` = GetSysColor as RGB).
    pub fn high_contrast(sys: impl Fn(SysColor) -> Rgb) -> Palette {
        let (window, text, hl, hl_text, gray, face, face_text) =
            (sys(SysColor::Window), sys(SysColor::WindowText), sys(SysColor::Highlight), sys(SysColor::HighlightText), sys(SysColor::GrayText), sys(SysColor::BtnFace), sys(SysColor::BtnText));
        Palette {
            dark: window.luminance() < 0.2,
            high_contrast: true,
            window: face,
            text: face_text,
            text_secondary: face_text,
            text_disabled: gray,
            field: window,
            field_focused: window,
            field_text: text,
            field_border: text,
            field_underline: text,
            button: face,
            button_hover: face,
            button_pressed: face,
            button_disabled: face,
            button_border: face_text,
            button_text: face_text,
            accent: hl,
            accent_hover: hl,
            accent_pressed: hl,
            accent_disabled: face,
            on_accent: hl_text,
            on_accent_disabled: gray,
            focus: face_text,
        }
    }
}

/// The system colours high-contrast mode uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysColor {
    Window,
    WindowText,
    Highlight,
    HighlightText,
    GrayText,
    BtnFace,
    BtnText,
}

/// `DEERMUDA_LAUNCHER_THEME`: `dark` or `light` instead of the system's setting (for screenshots and tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    System,
    Light,
    Dark,
}

impl Mode {
    pub fn parse(v: Option<&str>) -> Mode {
        match v.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("dark") => Mode::Dark,
            Some("light") => Mode::Light,
            _ => Mode::System,
        }
    }

    pub fn from_env() -> Mode {
        Mode::parse(std::env::var("DEERMUDA_LAUNCHER_THEME").ok().as_deref())
    }
}

/// What the user's Windows says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct System {
    /// Apps in dark mode (`AppsUseLightTheme` = 0). False where Windows doesn't say (older Windows, Wine).
    pub dark: bool,
    pub accent: Accent,
    pub high_contrast: bool,
}

/// Build the palette from what Windows says, honouring a forced mode.
pub fn palette_for(sys: &System, mode: Mode, hc_colors: impl Fn(SysColor) -> Rgb) -> Palette {
    if sys.high_contrast {
        return Palette::high_contrast(hc_colors);
    }
    let dark = match mode {
        Mode::System => sys.dark,
        Mode::Dark => true,
        Mode::Light => false,
    };
    Palette::new(dark, &sys.accent)
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg(subkey: &str, value: &str, flags: u32, buf: &mut [u8]) -> Option<usize> {
        let (k, v) = (wide(subkey), wide(value));
        let mut size = buf.len() as u32;
        // RegGetValueW: read only.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) };
        (r == 0).then_some(size as usize)
    }

    fn reg_dword(subkey: &str, value: &str) -> Option<u32> {
        let mut b = [0u8; 4];
        reg(subkey, value, RRF_RT_REG_DWORD, &mut b).map(|_| u32::from_le_bytes(b))
    }

    pub fn sys_color(c: SysColor) -> Rgb {
        use windows_sys::Win32::Graphics::Gdi::*;
        let i = match c {
            SysColor::Window => COLOR_WINDOW,
            SysColor::WindowText => COLOR_WINDOWTEXT,
            SysColor::Highlight => COLOR_HIGHLIGHT,
            SysColor::HighlightText => COLOR_HIGHLIGHTTEXT,
            SysColor::GrayText => COLOR_GRAYTEXT,
            SysColor::BtnFace => COLOR_BTNFACE,
            SysColor::BtnText => COLOR_BTNTEXT,
        };
        Rgb::from_colorref(unsafe { GetSysColor(i) })
    }

    fn high_contrast_on() -> bool {
        #[repr(C)]
        struct HighContrastW {
            cb_size: u32,
            flags: u32,
            scheme: *mut u16,
        }
        const SPI_GETHIGHCONTRAST: u32 = 0x0042;
        const HCF_HIGHCONTRASTON: u32 = 0x1;
        let mut hc = HighContrastW { cb_size: std::mem::size_of::<HighContrastW>() as u32, flags: 0, scheme: std::ptr::null_mut() };
        let ok = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cb_size, &mut hc as *mut _ as *mut _, 0) };
        ok != 0 && hc.flags & HCF_HIGHCONTRASTON != 0
    }

    pub fn read() -> System {
        let dark = reg_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0);
        let mut pal = [0u8; 64];
        let accent = match reg(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentPalette", RRF_RT_REG_BINARY, &mut pal) {
            Some(n) => Accent::from_palette(&pal[..n]),
            None => None,
        }
        .or_else(|| {
            // 0xAABBGGRR
            reg_dword(r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| Accent::derived(Rgb::from_colorref(c & 0xFF_FFFF)))
        })
        .unwrap_or_else(|| Accent::derived(sys_color(SysColor::Highlight)));
        System { dark, accent, high_contrast: high_contrast_on() }
    }
}

/// What the user's Windows says right now (read only).
pub fn system() -> System {
    #[cfg(windows)]
    return win::read();
    #[cfg(not(windows))]
    System { dark: false, accent: Accent::default(), high_contrast: false }
}

/// The palette for the window right now.
pub fn current() -> Palette {
    #[cfg(windows)]
    let sys_color = win::sys_color;
    #[cfg(not(windows))]
    let sys_color = |_c: SysColor| WHITE;
    palette_for(&system(), Mode::from_env(), sys_color)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This development PC's AccentPalette (Windows' default blue).
    const PALETTE: [u8; 32] = [
        0x99, 0xEB, 0xFF, 0, 0x4C, 0xC2, 0xFF, 0, 0x00, 0x91, 0xF8, 0, 0x00, 0x78, 0xD4, 0, 0x00, 0x67, 0xC0, 0, 0x00, 0x3E, 0x92, 0, 0x00, 0x1A, 0x68, 0, 0xF7, 0x63, 0x0C, 0,
    ];

    #[test]
    fn colour_basics() {
        assert_eq!(Rgb::hex(0x0078D4).colorref(), 0x00D47800);
        assert_eq!(Rgb::from_colorref(0x00D47800), Rgb(0x00, 0x78, 0xD4));
        assert_eq!(Rgb(0, 0, 0).mix(Rgb(200, 100, 50), 0.5), Rgb(100, 50, 25));
        assert!((contrast(BLACK, WHITE) - 21.0).abs() < 1e-9);
        assert_eq!(readable_on(Rgb::hex(0x4CC2FF)), BLACK);
        assert_eq!(readable_on(Rgb::hex(0x0067C0)), WHITE);
    }

    #[test]
    fn windows_accent_palette() {
        let a = Accent::from_palette(&PALETTE).unwrap();
        assert_eq!(a, Accent::default());
        assert_eq!((a.base, a.light[1], a.dark[0]), (Rgb::hex(0x0078D4), Rgb::hex(0x4CC2FF), Rgb::hex(0x0067C0)));
        assert!(Accent::from_palette(&PALETTE[..20]).is_none());
        let d = Accent::derived(Rgb::hex(0xC42B1C));
        assert!(d.light.iter().all(|c| c.luminance() > d.base.luminance()) && d.dark.iter().all(|c| c.luminance() < d.base.luminance()));
    }

    #[test]
    fn like_windows_11() {
        // dark: Light 2 with black text; light: Dark 1 with white text (what Windows 11's own apps do)
        let dark = Palette::new(true, &Accent::default());
        assert_eq!((dark.window, dark.accent, dark.on_accent), (Rgb::hex(0x202020), Rgb::hex(0x4CC2FF), BLACK));
        let light = Palette::new(false, &Accent::default());
        assert_eq!((light.window, light.accent, light.on_accent), (Rgb::hex(0xF3F3F3), Rgb::hex(0x0067C0), WHITE));
    }

    #[test]
    fn everything_stays_readable_with_any_accent() {
        let accents = [0x0078D4, 0xFFB900, 0xE81123, 0x107C10, 0xE3008C, 0x767676, 0x00B7C3, 0x881798, 0xFFFFFF, 0x000000, 0xFF8C00];
        for &a in &accents {
            for accent in [Accent::derived(Rgb::hex(a)), Accent::default()] {
                for dark in [false, true] {
                    let p = Palette::new(dark, &accent);
                    let what = format!("accent {a:06X} dark {dark}");
                    assert!(contrast(p.text, p.window) >= 7.0, "{what}");
                    assert!(contrast(p.text_secondary, p.window) >= 4.5, "{what}");
                    assert!(contrast(p.field_text, p.field) >= 7.0, "{what}");
                    assert!(contrast(p.field_text, p.field_focused) >= 7.0, "{what}");
                    assert!(contrast(p.button_text, p.button) >= 7.0, "{what}");
                    assert!(contrast(p.button_text, p.button_hover) >= 7.0, "{what}");
                    assert!(contrast(p.on_accent, p.accent) >= 4.5 || contrast(p.on_accent, p.accent) >= contrast(readable_on(p.accent), p.accent) - 1e-9, "{what}");
                    assert!(contrast(p.focus, p.window) >= 7.0, "{what}");
                    assert!(contrast(p.text_disabled, p.window) >= 2.0, "{what}");
                }
            }
        }
    }

    #[test]
    fn modes_and_high_contrast() {
        assert_eq!(Mode::parse(Some(" Dark ")), Mode::Dark);
        assert_eq!(Mode::parse(Some("light")), Mode::Light);
        assert_eq!(Mode::parse(Some("blue")), Mode::System);
        assert_eq!(Mode::parse(None), Mode::System);
        let sys = System { dark: true, accent: Accent::default(), high_contrast: false };
        let hc = |c: SysColor| match c {
            SysColor::Window | SysColor::BtnFace => BLACK,
            SysColor::Highlight => Rgb::hex(0x1AEBFF),
            SysColor::GrayText => Rgb::hex(0x3FF23F),
            _ => WHITE,
        };
        assert!(palette_for(&sys, Mode::System, hc).dark);
        assert!(!palette_for(&sys, Mode::Light, hc).dark, "a forced mode wins over the system");
        assert!(palette_for(&System { dark: false, ..sys }, Mode::Dark, hc).dark);
        let p = palette_for(&System { high_contrast: true, ..sys }, Mode::Light, hc);
        assert!(p.high_contrast && p.window == BLACK && p.text == WHITE && p.accent == Rgb::hex(0x1AEBFF), "high contrast always wins");
    }
}

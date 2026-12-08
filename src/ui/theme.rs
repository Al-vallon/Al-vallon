//! Centralized semantic theme roles and terminal capability fallbacks.

use std::sync::OnceLock;
use ratatui::style::Color;
use crate::core::state::ThemeKind;
use crate::config::{Config, ThemeColorsConfig};

#[derive(Debug, Clone)]
pub struct ThemeEnv { pub no_color: bool, pub term_dumb: bool, pub truecolor: bool, pub colorfgbg: Option<String>, pub unicode: bool }
impl ThemeEnv {
    pub fn from_env() -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        let term = std::env::var("TERM").unwrap_or_default();
        let term_dumb = term.is_empty() || term == "dumb";
        let truecolor = std::env::var("COLORTERM").map(|v| v.contains("truecolor") || v.contains("24bit")).unwrap_or(false) || term.contains("256color") || term.contains("truecolor") || term.contains("direct");
        let colorfgbg = std::env::var("COLORFGBG").ok();
        let unicode = !term_dumb && std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")).or_else(|_| std::env::var("LC_CTYPE")).map(|v| v.to_lowercase().contains("utf-8") || v.to_lowercase().contains("utf8")).unwrap_or(true);
        Self { no_color, term_dumb, truecolor, colorfgbg, unicode }
    }
    pub fn prefers_light(&self) -> bool {
        if let Some(v) = &self.colorfgbg { if let Some(bg) = v.split(';').filter_map(|p| p.parse::<u8>().ok()).next_back() { return bg >= 8; } }
        false
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub kind: ThemeKind, pub bg: Color, pub fg: Color, pub accent: Color, pub dim: Color,
    pub border: Color, pub border_focus: Color, pub selected_bg: Color, pub selected_fg: Color,
    pub bar: Color, pub bar_simulated: Color, pub violet: Color, pub cyan: Color,
    pub ok: Color, pub warn: Color, pub error: Color, pub no_color: bool, pub unicode: bool,
}
impl Theme {
    pub fn resolve(kind: ThemeKind, env: &ThemeEnv) -> Self {
        let custom = if kind == ThemeKind::Custom { Some(custom_colors()) } else { None };
        Self::resolve_with_colors(kind, env, custom)
    }

    fn resolve_with_colors(kind: ThemeKind, env: &ThemeEnv, custom: Option<&ThemeColorsConfig>) -> Self {
        let effective = match kind { ThemeKind::Adaptive => if env.prefers_light() { ThemeKind::Light } else { ThemeKind::Dark }, ThemeKind::Custom => ThemeKind::Dark, other => other };
        let mut t = if effective == ThemeKind::Light { light() } else { dark() };
        if kind == ThemeKind::Custom { apply_custom_colors(&mut t, custom); }
        t.kind = kind;
        if env.no_color || env.term_dumb { t = no_color(t); } else if !env.truecolor { t = downgrade(t); }
        t.no_color = env.no_color || env.term_dumb;
        t.unicode = env.unicode;
        t
    }

    pub fn fg(&self, c: Color) -> Color { if self.no_color { Color::Reset } else { c } }
}

// Read once: theme rendering runs every frame, but the palette is fixed for the process.
fn custom_colors() -> &'static ThemeColorsConfig {
    static COLORS: OnceLock<ThemeColorsConfig> = OnceLock::new();
    COLORS.get_or_init(|| Config::load().map(|config| config.theme.colors).unwrap_or_default())
}
fn role_color(value: &Option<String>) -> Option<Color> {
    ThemeColorsConfig::rgb(value.as_deref()).map(|[r, g, b]| Color::Rgb(r, g, b))
}
fn apply_custom_colors(theme: &mut Theme, colors: Option<&ThemeColorsConfig>) {
    let Some(c) = colors else { return };
    macro_rules! assign { ($field:ident, $source:ident) => { if let Some(color) = role_color(&c.$source) { theme.$field = color; } }; }
    assign!(bg, background); assign!(fg, foreground); assign!(accent, accent); assign!(dim, dim);
    assign!(border, border); assign!(border_focus, border_focus); assign!(selected_bg, selected_bg); assign!(selected_fg, selected_fg);
    assign!(bar, bar); assign!(bar_simulated, bar_simulated); assign!(violet, violet); assign!(cyan, cyan);
    assign!(ok, ok); assign!(warn, warn); assign!(error, error);
}

fn dark() -> Theme {
    Theme { kind: ThemeKind::Dark, bg: Color::Rgb(0x12,0x0e,0x1c), fg: Color::Rgb(0xf4,0xee,0xff), accent: Color::Rgb(0xc0,0x84,0xfc), dim: Color::Rgb(0x9b,0x93,0xb8), border: Color::Rgb(0x4c,0x3d,0x72), border_focus: Color::Rgb(0x2d,0xd4,0xbf), selected_bg: Color::Rgb(0x2e,0x1f,0x4d), selected_fg: Color::Rgb(0xf8,0xf5,0xff), bar: Color::Rgb(0x22,0xd3,0xee), bar_simulated: Color::Rgb(0xa7,0x8b,0xfa), violet: Color::Rgb(0xc0,0x84,0xfc), cyan: Color::Rgb(0x2d,0xd4,0xbf), ok: Color::Rgb(0x34,0xd3,0x99), warn: Color::Rgb(0xfb,0xbf,0x24), error: Color::Rgb(0xfb,0x71,0x85), no_color: false, unicode: true }
}
fn light() -> Theme {
    Theme { kind: ThemeKind::Light, bg: Color::Rgb(0xf6,0xf2,0xff), fg: Color::Rgb(0x1e,0x16,0x32), accent: Color::Rgb(0x7c,0x3a,0xed), dim: Color::Rgb(0x6d,0x63,0x86), border: Color::Rgb(0xd4,0xc4,0xf5), border_focus: Color::Rgb(0x0f,0x76,0x6e), selected_bg: Color::Rgb(0xe9,0xdd,0xff), selected_fg: Color::Rgb(0x1e,0x16,0x32), bar: Color::Rgb(0x0f,0x76,0x6e), bar_simulated: Color::Rgb(0x7c,0x3a,0xed), violet: Color::Rgb(0x7c,0x3a,0xed), cyan: Color::Rgb(0x0f,0x76,0x6e), ok: Color::Rgb(0x05,0x80,0x4b), warn: Color::Rgb(0xb4,0x53,0x09), error: Color::Rgb(0xbe,0x12,0x3c), no_color: false, unicode: true }
}
fn no_color(mut t: Theme) -> Theme {
    t.bg=Color::Reset; t.fg=Color::Reset; t.accent=Color::Reset; t.dim=Color::Reset; t.border=Color::Reset; t.border_focus=Color::Reset; t.selected_bg=Color::Reset; t.selected_fg=Color::Reset; t.bar=Color::Reset; t.bar_simulated=Color::Reset; t.violet=Color::Reset; t.cyan=Color::Reset; t.ok=Color::Reset; t.warn=Color::Reset; t.error=Color::Reset; t
}
fn downgrade(mut t: Theme) -> Theme {
    fn basic(c: Color) -> Color {
        match c {
            Color::Rgb(r, g, b) => {
                if r > 150 && b > 150 && g + 40 < r.max(b) {
                    Color::Magenta
                } else if g > 120 && b > 140 && r + 30 < g.max(b) {
                    Color::Cyan
                } else if r > 180 && g > 150 && b < 120 {
                    Color::Yellow
                } else if r > g && r > b && r > 140 {
                    Color::Red
                } else if g > r && g > b && g > 120 {
                    Color::Green
                } else if b > r && b > g && b > 100 {
                    Color::Blue
                } else if r as u32 + g as u32 + b as u32 > 480 {
                    Color::White
                } else if r as u32 + g as u32 + b as u32 > 180 {
                    Color::Gray
                } else {
                    Color::Black
                }
            }
            other => other,
        }
    }

    t.bg = basic(t.bg);
    t.fg = basic(t.fg);
    t.accent = basic(t.accent);
    t.dim = basic(t.dim);
    t.border = basic(t.border);
    t.border_focus = basic(t.border_focus);
    t.selected_bg = basic(t.selected_bg);
    t.selected_fg = basic(t.selected_fg);
    t.bar = basic(t.bar);
    t.bar_simulated = basic(t.bar_simulated);
    t.violet = basic(t.violet);
    t.cyan = basic(t.cyan);
    t.ok = basic(t.ok);
    t.warn = basic(t.warn);
    t.error = basic(t.error);
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    fn env() -> ThemeEnv { ThemeEnv { no_color:false, term_dumb:false, truecolor:true, colorfgbg:None, unicode:true } }
    #[test] fn dark_light_adaptive_resolve() { let e=env(); assert_eq!(Theme::resolve(ThemeKind::Dark,&e).fg,dark().fg); assert_eq!(Theme::resolve(ThemeKind::Light,&e).fg,light().fg); assert_eq!(Theme::resolve(ThemeKind::Adaptive,&e).fg,dark().fg); }
    #[test] fn adaptive_uses_colorfgbg_light() { let mut e=env(); e.colorfgbg=Some("0;15".into()); assert_eq!(Theme::resolve(ThemeKind::Adaptive,&e).fg,light().fg); }
    #[test] fn custom_role_overrides_work_and_other_roles_keep_defaults() { let colors=ThemeColorsConfig { background:Some("#101820".into()), accent:Some("#F2AA4C".into()), ..Default::default() }; let t=Theme::resolve_with_colors(ThemeKind::Custom,&env(),Some(&colors)); assert_eq!(t.bg,Color::Rgb(16,24,32)); assert_eq!(t.accent,Color::Rgb(242,170,76)); assert_eq!(t.fg,dark().fg); }
    #[test] fn no_color_forces_reset() { let mut e=env(); e.no_color=true; let t=Theme::resolve(ThemeKind::Dark,&e); assert!(t.no_color); assert_eq!(t.fg,Color::Reset); assert_eq!(t.bar,Color::Reset); }
    #[test] fn term_dumb_forces_no_color_and_no_unicode() { let mut e=env(); e.term_dumb=true; e.unicode=false; let t=Theme::resolve(ThemeKind::Dark,&e); assert!(t.no_color); assert!(!t.unicode); }
}

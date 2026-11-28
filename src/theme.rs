use gpui::{App, Hsla, px, rgb};
use gpui_kit::component::{Theme, ThemeMode};

pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Classic Windows-style dark palette (flat, square, low-contrast chrome).
pub mod palette {
    use super::color;
    use gpui::Hsla;

    pub fn bg() -> Hsla {
        color(0x1E_1E_1E)
    }
    pub fn surface() -> Hsla {
        color(0x25_25_25)
    }
    pub fn elevated() -> Hsla {
        color(0x2D_2D_2D)
    }
    pub fn border() -> Hsla {
        color(0x3C_3C_3C)
    }
    pub fn text() -> Hsla {
        color(0xDD_DD_DD)
    }
    pub fn muted() -> Hsla {
        color(0x9A_9A_9A)
    }
    pub fn primary() -> Hsla {
        color(0x00_7A_CC)
    }
    pub fn primary_hover() -> Hsla {
        color(0x1A_8C_E0)
    }
    pub fn success() -> Hsla {
        color(0x4E_C9_B0)
    }
    pub fn danger() -> Hsla {
        color(0xF1_4C_4C)
    }
    pub fn warning() -> Hsla {
        color(0xCC_A7_00)
    }
}

pub fn install(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.background = palette::bg();
        theme.foreground = palette::text();
        theme.border = palette::border();
        theme.muted = palette::elevated();
        theme.muted_foreground = palette::muted();
        theme.input = color(0x1A_1A_1A);
        theme.popover = palette::surface();
        theme.popover_foreground = palette::text();
        theme.group_box = palette::surface();
        theme.group_box_foreground = palette::text();
        theme.table = palette::surface();
        theme.table_even = palette::elevated();
        theme.table_hover = palette::elevated();
        theme.table_head = palette::surface();
        theme.table_head_foreground = palette::muted();

        theme.primary = palette::primary();
        theme.primary_hover = palette::primary_hover();
        theme.primary_active = palette::primary();
        theme.primary_foreground = color(0xFF_FF_FF);
        theme.button_primary = palette::primary();
        theme.button_primary_hover = palette::primary_hover();
        theme.button_primary_active = palette::primary();
        theme.button_primary_foreground = color(0xFF_FF_FF);

        theme.secondary = palette::elevated();
        theme.secondary_hover = color(0x38_38_38);
        theme.secondary_active = color(0x38_38_38);
        theme.secondary_foreground = palette::text();
        theme.button = palette::elevated();
        theme.button_hover = color(0x38_38_38);
        theme.button_active = color(0x38_38_38);
        theme.button_foreground = palette::text();

        theme.accent = palette::elevated();
        theme.accent_foreground = palette::text();
        theme.danger = palette::danger();
        theme.success = palette::success();
        theme.warning = palette::warning();
        theme.info = palette::primary();

        theme.title_bar = palette::bg();
        theme.title_bar_border = palette::border();
        theme.tab_bar = palette::surface();
        theme.tab = palette::surface();
        theme.tab_active = palette::bg();
        theme.tab_foreground = palette::muted();
        theme.tab_active_foreground = palette::text();

        // Square, classic controls.
        theme.radius = px(2.);
        theme.radius_lg = px(3.);
        theme.font_size = px(15.);
    });
}

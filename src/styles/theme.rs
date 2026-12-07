use gpui_kit::{
    App, Hsla, SharedString, Window,
    component::{ActiveTheme as _, Theme, ThemeMode},
    px, rgb, rgba,
};

#[inline]
pub fn hex_color(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

#[inline]
pub fn rgba_color(val: u32) -> Hsla {
    Hsla::from(rgba(val))
}

/// Semantic cockpit palette strictly derived from AGENTS.md tokens.
#[derive(Debug, Clone, Copy)]
pub struct OphanColors {
    pub is_dark: bool,
    pub background: Hsla,
    pub foreground: Hsla,
    pub secondary_text: Hsla,
    pub surface: Hsla,
    pub card: Hsla,
    pub popover: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub destructive: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_primary: Hsla,
    pub sidebar_primary_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_border: Hsla,
    pub chart_1: Hsla,
    pub chart_2: Hsla,
    pub chart_3: Hsla,
    pub chart_4: Hsla,
    pub chart_5: Hsla,

    // Telemetry status accents harmonized with the AGENTS.md palette
    pub ram_used: Hsla,
    pub ram_standby: Hsla,
    pub ram_free: Hsla,
    pub table_even: Hsla,
    pub row_hover: Hsla,
}

impl OphanColors {
    pub fn from_mode(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                background: hex_color(0x111111),
                foreground: hex_color(0xf5f5f5),
                secondary_text: hex_color(0xc4c4c4),
                surface: hex_color(0x1a1a1a),
                card: hex_color(0x161616),
                popover: hex_color(0x1e1e1e),

                primary: hex_color(0xf5a623),
                primary_foreground: hex_color(0x111111),

                secondary: hex_color(0x262626),
                muted: hex_color(0x262626),
                muted_foreground: hex_color(0xa3a3a3),
                accent: hex_color(0x303030),

                destructive: hex_color(0xf87171),

                border: rgba_color(0xffffff1a),
                input: rgba_color(0xffffff24),
                ring: hex_color(0xf5a623),

                sidebar: hex_color(0x141414),
                sidebar_foreground: hex_color(0xf5f5f5),
                sidebar_primary: hex_color(0xf5a623),
                sidebar_primary_foreground: hex_color(0x111111),
                sidebar_accent: hex_color(0x262626),
                sidebar_border: rgba_color(0xffffff1a),

                chart_1: hex_color(0xf5a623),
                chart_2: hex_color(0xd97706),
                chart_3: hex_color(0xb45309),
                chart_4: hex_color(0x854d0e),
                chart_5: hex_color(0x713f12),

                ram_used: hex_color(0xf5a623),
                ram_standby: hex_color(0xd97706),
                ram_free: hex_color(0x4ade80),

                table_even: hex_color(0x141414),
                row_hover: hex_color(0x242424),
            }
        } else {
            Self {
                is_dark: false,
                background: hex_color(0xf5f5f5),
                foreground: hex_color(0x171717),
                secondary_text: hex_color(0x404040),
                surface: hex_color(0xebebeb),
                card: hex_color(0xffffff),
                popover: hex_color(0xffffff),

                primary: hex_color(0x8c570c),
                primary_foreground: hex_color(0xffffff),

                secondary: hex_color(0xe5e5e5),
                muted: hex_color(0xebebeb),
                muted_foreground: hex_color(0x5c5c5c),
                accent: hex_color(0xf5e6c8),

                destructive: hex_color(0xb91c1c),

                border: hex_color(0xd4d4d4),
                input: hex_color(0xc4c4c4),
                ring: hex_color(0x8c570c),

                sidebar: hex_color(0xeeeeee),
                sidebar_foreground: hex_color(0x171717),
                sidebar_primary: hex_color(0x8c570c),
                sidebar_primary_foreground: hex_color(0xffffff),
                sidebar_accent: hex_color(0xe5e5e5),
                sidebar_border: hex_color(0xd4d4d4),

                chart_1: hex_color(0x8c570c),
                chart_2: hex_color(0xd97706),
                chart_3: hex_color(0x92400e),
                chart_4: hex_color(0x78350f),
                chart_5: hex_color(0x451a03),

                ram_used: hex_color(0x8c570c),
                ram_standby: hex_color(0x92400e),
                ram_free: hex_color(0x137336),

                table_even: hex_color(0xf0f0f0),
                row_hover: hex_color(0xe5e5e5),
            }
        }
    }

    pub fn current(cx: &App) -> Self {
        Self::from_mode(cx.theme().is_dark())
    }

    pub fn cpu_heat_bg(&self, pct: f32) -> Option<Hsla> {
        if pct >= 50.0 {
            Some(self.destructive.opacity(0.22))
        } else if pct >= 20.0 {
            Some(self.primary.opacity(0.16))
        } else if pct >= 5.0 {
            Some(self.primary.opacity(0.08))
        } else {
            None
        }
    }

    pub fn mem_heat_bg(&self, bytes: u64) -> Option<Hsla> {
        const MB: u64 = 1024 * 1024;
        if bytes >= 4096 * MB {
            Some(self.primary.opacity(0.22))
        } else if bytes >= 1536 * MB {
            Some(self.ram_standby.opacity(0.16))
        } else if bytes >= 512 * MB {
            Some(self.ram_standby.opacity(0.08))
        } else {
            None
        }
    }

    pub fn load_color(&self, pct: f32) -> Hsla {
        if pct >= 85.0 {
            self.destructive
        } else if pct >= 60.0 {
            self.primary
        } else {
            self.chart_2
        }
    }
}

/// Applies the exact AGENTS.md Light or Dark tokens onto gpui-kit's global Theme.
pub fn apply_ophan_theme(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
    Theme::change(mode, None, cx);
    let c = OphanColors::from_mode(mode.is_dark());

    Theme::update(cx, |theme| {
        theme.mode = mode;
        theme.radius = px(6.0);
        theme.radius_lg = px(8.0);
        theme.font_size = px(16.0);
        theme.mono_font_size = px(14.0);
        theme.mono_font_family = SharedString::from("JetBrains Mono");

        theme.colors.background = c.background;
        theme.colors.foreground = c.foreground;
        theme.colors.primary = c.primary;
        theme.colors.primary_foreground = c.primary_foreground;
        theme.colors.primary_hover = if c.is_dark {
            hex_color(0xf7b94c)
        } else {
            hex_color(0xa16610)
        };
        theme.colors.primary_active = if c.is_dark {
            hex_color(0xd98e14)
        } else {
            hex_color(0x734608)
        };

        theme.colors.secondary = c.secondary;
        theme.colors.secondary_foreground = c.foreground;
        theme.colors.secondary_hover = c.accent;
        theme.colors.secondary_active = c.surface;

        theme.colors.muted = c.muted;
        theme.colors.muted_foreground = c.muted_foreground;
        theme.colors.accent = c.accent;
        theme.colors.accent_foreground = c.foreground;

        theme.colors.border = c.border;
        theme.colors.input = c.input;
        theme.colors.ring = c.ring;

        theme.colors.danger = c.destructive;
        theme.colors.danger_foreground = if c.is_dark {
            hex_color(0x1b0d06)
        } else {
            hex_color(0xfff6f1)
        };
        theme.colors.danger_hover = if c.is_dark {
            hex_color(0xffa098)
        } else {
            hex_color(0xc9352c)
        };
        theme.colors.danger_active = if c.is_dark {
            hex_color(0xe56f65)
        } else {
            hex_color(0x961e17)
        };

        theme.colors.popover = c.popover;
        theme.colors.popover_foreground = c.foreground;

        theme.colors.sidebar = c.sidebar;
        theme.colors.sidebar_foreground = c.sidebar_foreground;
        theme.colors.sidebar_accent = c.sidebar_accent;
        theme.colors.sidebar_accent_foreground = c.foreground;
        theme.colors.sidebar_border = c.sidebar_border;
        theme.colors.sidebar_primary = c.sidebar_primary;
        theme.colors.sidebar_primary_foreground = c.sidebar_primary_foreground;

        theme.colors.title_bar = c.sidebar;
        theme.colors.title_bar_border = c.border;
        theme.colors.status_bar = c.sidebar;
        theme.colors.status_bar_border = c.border;

        theme.colors.group_box = c.card;
        theme.colors.group_box_foreground = c.foreground;

        theme.colors.list = c.card;
        theme.colors.list_hover = c.row_hover;
        theme.colors.list_active = c.accent;
        theme.colors.list_active_border = c.primary;
        theme.colors.list_even = c.table_even;
        theme.colors.list_head = c.surface;

        theme.colors.table = c.card;
        theme.colors.table_head = c.surface;
        theme.colors.table_head_foreground = c.muted_foreground;
        theme.colors.table_hover = c.row_hover;
        theme.colors.table_active = c.accent;
        theme.colors.table_active_border = c.primary;
        theme.colors.table_even = c.table_even;
        theme.colors.table_row_border = c.border;

        theme.colors.progress_bar = c.primary;
        theme.colors.slider_bar = c.primary;
        theme.colors.slider_thumb = c.primary;
        theme.colors.switch = c.input;
        theme.colors.switch_thumb = if c.is_dark {
            hex_color(0xe7ecea)
        } else {
            hex_color(0xffffff)
        };
        theme.colors.caret = c.primary;
        theme.colors.selection = c.primary.opacity(0.26);
        theme.colors.scrollbar = c.background.opacity(0.0);
        theme.colors.scrollbar_thumb = c.border;
        theme.colors.scrollbar_thumb_hover = c.ring;
        theme.colors.link = c.primary;
        theme.colors.link_hover = theme.colors.primary_hover;
        theme.colors.link_active = theme.colors.primary_active;

        theme.colors.tab_bar = c.surface;
        theme.colors.tab_bar_segmented = c.surface;
        theme.colors.tab_active = c.card;
        theme.colors.tab_active_foreground = c.foreground;
        theme.colors.tab_foreground = c.muted_foreground;

        theme.colors.chart_1 = c.chart_1;
        theme.colors.chart_2 = c.chart_2;
        theme.colors.chart_3 = c.chart_3;
        theme.colors.chart_4 = c.chart_4;
        theme.colors.chart_5 = c.chart_5;
        theme.colors.chart_grid = c.border;

        theme.colors.button_primary = c.primary;
        theme.colors.button_primary_foreground = c.primary_foreground;
        theme.colors.button_primary_hover = theme.colors.primary_hover;
        theme.colors.button_primary_active = theme.colors.primary_active;

        theme.colors.button_secondary = c.secondary;
        theme.colors.button_secondary_foreground = c.foreground;
        theme.colors.button_secondary_hover = c.accent;
        theme.colors.button_secondary_active = c.surface;

        theme.colors.button_danger = c.destructive;
        theme.colors.button_danger_foreground = theme.colors.danger_foreground;
        theme.colors.button_danger_hover = theme.colors.danger_hover;
        theme.colors.button_danger_active = theme.colors.danger_active;

        theme.colors.success = c.ram_free;
        theme.colors.success_foreground = c.primary_foreground;
        theme.colors.warning = c.ram_standby;
        theme.colors.warning_foreground = c.primary_foreground;
        theme.colors.info = c.chart_2;
        theme.colors.info_foreground = c.foreground;
        theme.colors.overlay = if c.is_dark {
            rgba_color(0x00000099)
        } else {
            rgba_color(0x11181a44)
        };
        theme.colors.window_border = c.border;
    });

    if let Some(w) = window {
        w.set_rem_size(px(16.0));
        w.refresh();
    }
    cx.refresh_windows();
}

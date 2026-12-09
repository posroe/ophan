use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, Styled as _, component::StyledExt as _, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::infra::telemetry::CpuCoreInfo;
use crate::styles::theme::OphanColors;

/// Edge-to-edge cardless Hardware Equalizer Matrix separated by 1px hairline rules.
pub fn render_core_grid(
    cores: &[CpuCoreInfo],
    colors: &OphanColors,
    detailed: bool,
) -> AnyElement {
    let total = cores.len();
    let cols: u16 = if !detailed {
        if total >= 8 { 4 } else { total.max(1) as u16 }
    } else if total >= 16 {
        8
    } else if total >= 8 {
        4
    } else {
        total.max(1) as u16
    };
    let cols_usize = cols.max(1) as usize;
    let total_rows = total.max(1).div_ceil(cols_usize);

    div()
        .w_full()
        .border_b_1()
        .border_color(colors.border)
        .grid()
        .grid_cols(cols)
        .children(cores.iter().enumerate().map(|(idx, core)| {
            let pct = core.usage_pct.clamp(0.0, 100.0);
            let bar_color = colors.load_color(pct);
            let col_idx = idx % cols_usize;
            let row_idx = idx / cols_usize;
            let is_last_col = col_idx + 1 == cols_usize;
            let is_last_row = row_idx + 1 >= total_rows;

            div()
                .px_5()
                .py_4()
                .border_color(colors.border.opacity(0.6))
                .when(!is_last_col, |s| s.border_r_1())
                .when(!is_last_row, |s| s.border_b_1())
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(36.0))
                        .rounded(px(2.0))
                        .bg(colors.secondary)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(div().w_full().h(relative(pct / 100.0)).bg(bar_color)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(format!("C{:02}", core.index)),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(colors.foreground)
                                .child(format!("{:.0}%", pct)),
                        ),
                )
        }))
        .into_any_element()
}

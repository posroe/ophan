use gpui_kit::{
    AnyElement, Hsla, IntoElement, ParentElement as _, Styled as _,
    component::StyledExt as _, div, prelude::FluentBuilder as _,
};

use crate::styles::theme::OphanColors;

pub struct SpecCell {
    pub label: String,
    pub value: String,
    pub detail: Option<String>,
    pub accent: Option<Hsla>,
}

/// Edge-to-edge cardless hairline specification strip divided by 1px internal rules.
pub fn render_spec_strip(
    cells: Vec<SpecCell>,
    cols: u16,
    colors: &OphanColors,
) -> AnyElement {
    let cols_usize = (cols.max(1)) as usize;
    let total = cells.len();
    let total_rows = total.div_ceil(cols_usize);

    div()
        .w_full()
        .bg(colors.surface.opacity(0.22))
        .border_b_1()
        .border_color(colors.border)
        .grid()
        .grid_cols(cols)
        .children(cells.into_iter().enumerate().map(|(idx, cell)| {
            let col_idx = idx % cols_usize;
            let row_idx = idx / cols_usize;
            let is_last_col = col_idx + 1 == cols_usize || idx + 1 == total;
            let is_last_row = row_idx + 1 >= total_rows;

            div()
                .px_5()
                .py_3()
                .border_color(colors.border)
                .when(!is_last_col, |s| s.border_r_1())
                .when(!is_last_row, |s| s.border_b_1())
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(colors.muted_foreground)
                        .child(cell.label),
                )
                .child(
                    div()
                        .text_xl()
                        .font_semibold()
                        .text_color(cell.accent.unwrap_or(colors.foreground))
                        .truncate()
                        .child(cell.value),
                )
                .when_some(cell.detail, |this, det| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(colors.secondary_text)
                            .truncate()
                            .child(det),
                    )
                })
        }))
        .into_any_element()
}

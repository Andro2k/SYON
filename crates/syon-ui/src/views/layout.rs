//! Rejillas que recuerdan dónde dejó la persona cada widget.

use crate::bridge::EngineBridge;
use gpui_kit::component::grid_layout::{GridArea, GridLayoutEvent, GridLayoutState};
use gpui_kit::{AppContext as _, Context, Entity, Subscription};
use std::rc::Rc;
use syon_app::WidgetPlacement;

/// Columnas de las rejillas de SYON.
const COLUMNS: usize = 12;

/// La rejilla de `screen` como se dejó la última vez, que se guarda cada vez que la persona mueve o
/// redimensiona un widget.
pub(super) fn saved_grid<V: 'static>(
    screen: &'static str,
    defaults: impl IntoIterator<Item = GridArea>,
    bridge: Rc<EngineBridge>,
    cx: &mut Context<V>,
) -> (Entity<GridLayoutState>, Subscription) {
    let areas = restore(defaults, &bridge.widget_layout(screen));
    let grid = cx.new(|cx| GridLayoutState::new(cx).default_areas(areas));
    let saving = cx.subscribe(&grid, move |_, _, event: &GridLayoutEvent, _| {
        if let GridLayoutEvent::Change(areas) = event
            && let Err(error) = bridge.save_widget_layout(screen, placements(areas))
        {
            log::warn!("interfaz: no se pudo guardar la disposición: {error}");
        }
    });
    (grid, saving)
}

/// Aplica lo guardado sobre la disposición de partida. Manda la de partida en qué widgets hay y en sus
/// tamaños mínimos, así que uno nuevo aparece aunque lo guardado sea anterior.
fn restore(
    defaults: impl IntoIterator<Item = GridArea>,
    saved: &[WidgetPlacement],
) -> Vec<GridArea> {
    defaults
        .into_iter()
        .map(|mut area| {
            if let Some(widget) = saved.iter().find(|widget| *area.id == *widget.id) {
                area.col_span = widget.col_span.max(area.min_col_span).min(COLUMNS);
                area.row_span = widget.row_span.max(area.min_row_span);
                area.col = widget.col.min(COLUMNS - area.col_span);
                area.row = widget.row;
            }
            area
        })
        .collect()
}

fn placements(areas: &[GridArea]) -> Vec<WidgetPlacement> {
    areas
        .iter()
        .map(|area| WidgetPlacement {
            id: area.id.to_string(),
            col: area.col,
            row: area.row,
            col_span: area.col_span,
            row_span: area.row_span,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_guardado_se_aplica_sin_saltarse_los_limites_ni_perder_widgets() {
        let defaults = [
            GridArea::new("uno").col_span(6).row_span(4).min_span(4, 3),
            GridArea::new("nuevo").col(6).col_span(6).row_span(4),
        ];
        let saved = [WidgetPlacement {
            id: "uno".to_owned(),
            col: 11,
            row: 2,
            col_span: 1,
            row_span: 9,
        }];

        let areas = restore(defaults.clone(), &saved);

        let uno = &areas[0];
        assert_eq!((uno.col, uno.row, uno.col_span, uno.row_span), (8, 2, 4, 9));
        assert_eq!(areas[1], defaults[1]);
    }
}

//! Panels geometry.
use super::*;
pub fn brightness_popup(win_w: f32) -> RectF {
    let design = crate::config::design();
    let rect = topbar_rect(win_w);
    let w = design
        .brightness
        .width
        .min((rect.w - 2.0 * design.panels.edge_inset).max(1.0));
    let h = design.brightness.height;
    RectF {
        x: rect.right() - design.panels.edge_inset - w,
        y: rect.bottom() + design.panels.edge_inset,
        w,
        h,
    }
}

/// Card of the session menu, anchored under the top-bar user button.
pub fn power_menu_rect(win_w: f32, win_h: f32) -> RectF {
    let design = crate::config::design();
    if tablet_mode() {
        let (width, height) = if android_mode() {
            (600., 400.)
        } else {
            (440., 332.)
        };
        let w = (win_w - 32.0).clamp(1.0, width);
        let h = (win_h - 32.0).clamp(1.0, height);
        return RectF {
            x: (win_w - w) / 2.0,
            y: (win_h - h) / 2.0,
            w,
            h,
        };
    }
    let bar = topbar_rect(win_w);
    let w = design
        .power
        .width
        .min((bar.w - 2.0 * design.panels.edge_inset).max(1.0));
    let rows = POWER_ACTIONS.len() as f32;
    let h = 2.0 * design.power.padding
        + rows * design.power.row_height
        + (rows - 1.0) * design.power.row_gap;
    RectF {
        x: bar.right() - design.panels.edge_inset - w,
        y: bar.bottom() + design.panels.edge_inset,
        w,
        h,
    }
}

/// Screen rectangle of one session-menu row.
pub fn power_row_rect(win_w: f32, win_h: f32, index: usize) -> RectF {
    let design = crate::config::design();
    let card = power_menu_rect(win_w, win_h);
    if android_mode() {
        return power::android_button(card, index);
    }
    if tablet_mode() {
        let pad = 24.0f32.min(card.w / 10.0);
        let gap = 16.0;
        let header = 64.0f32.min(card.h / 4.0);
        let footer = 64.0f32.min(card.h / 4.0);
        let height = (card.h - header - footer - pad - gap).max(1.0);
        return if index < 2 {
            RectF {
                x: card.x + pad + index as f32 * ((card.w - 2.0 * pad + gap) / 2.0),
                y: card.y + header,
                w: (card.w - 2.0 * pad - gap) / 2.0,
                h: height,
            }
        } else {
            RectF {
                x: card.x + pad,
                y: card.bottom() - pad - footer,
                w: card.w - 2.0 * pad,
                h: footer,
            }
        };
    }
    RectF {
        x: card.x + design.power.padding,
        y: card.y
            + design.power.padding
            + index as f32 * (design.power.row_height + design.power.row_gap),
        w: card.w - 2.0 * design.power.padding,
        h: design.power.row_height,
    }
}

/// Index of the session-menu row under `pos`, if any.
pub fn power_row_at(win_w: f32, win_h: f32, pos: Point<f64, Logical>) -> Option<usize> {
    (0..POWER_ACTIONS.len()).find(|i| power_row_rect(win_w, win_h, *i).contains(pos))
}

fn column_gap() -> f32 {
    if android_mode() {
        24.
    } else {
        48.
    }
}

pub fn quick_settings_rect(win_w: f32, win_h: f32) -> RectF {
    let design = crate::config::design();
    if tablet_mode() {
        let d = &design.shade;
        if d.fullscreen || android_mode() {
            let margin = sheet_inset(win_w);
            let width = if android_mode() && !d.fullscreen {
                (win_w - 2. * margin).min(d.width.min(720.)).max(1.)
            } else if shade_split(win_w) {
                ((win_w - 2.0 * margin).min(d.width) - column_gap()) / 2.0
            } else {
                (win_w - 2.0 * margin).min(d.width).max(1.0)
            };
            let panel = RectF {
                x: if shade_split(win_w) {
                    (win_w - 2.0 * width - column_gap()) / 2.0
                } else {
                    (win_w - width) / 2.0
                },
                y: top_inset() + margin,
                w: width,
                h: if android_mode() {
                    (win_h - top_inset() - margin - design.dock.margin).clamp(1.0, d.height)
                } else {
                    (win_h - top_inset() - 2.0 * margin).max(1.0)
                },
            };
            // In a split shade an odd viewport can give both columns a
            // fractional source width. Keep cached text at native scale
            // and let any spare pixel fall in the outside margin.
            return if android_mode() {
                let w = panel.w.floor().max(1.);
                let columns = if shade_split(win_w) { 2. } else { 1. };
                RectF {
                    x: (panel.x + (panel.w - w) * columns / 2.).round(),
                    y: panel.y.round(),
                    w,
                    h: panel.h.round().max(1.),
                }
            } else {
                panel
            };
        }
        let w = d.width.min((win_w - 2.0 * d.margin).max(1.0));
        let h = d
            .height
            .min((win_h - top_inset() - 2.0 * d.margin - bottom_inset()).max(1.0));
        return RectF {
            x: (win_w - w) / 2.0,
            y: top_inset() + d.margin,
            w,
            h,
        };
    }
    if smart_dock() {
        let gap = 8.0f32.min(win_w / 8.0).min(win_h / 8.0);
        let width = (win_w - 2.0 * gap).clamp(1.0, 540.0);
        let bottom = (win_h - bottom_inset() - gap).max(1.0);
        let qs = &design.quick_settings;
        // The same card must also fit a notification and its fixed footer.
        let rows = design
            .smart_dock
            .tiles
            .len()
            .div_ceil(quick_columns(width))
            .max(2) as f32;
        let content =
            quick_tiles_top() + rows * qs.tile_height + (rows - 1.) * qs.tile_gap + qs.padding;
        let height = (bottom - gap).clamp(1.0, content.max(1.0));
        return RectF {
            x: win_w - gap - width,
            y: bottom - height,
            w: width,
            h: height,
        };
    }
    let bar = topbar_rect(win_w);
    let w = (bar.w - 2.0 * design.panels.edge_inset).clamp(1.0, design.quick_settings.width);
    let h = design.quick_settings.height.min(
        (win_h - bar.bottom() - design.panels.bottom_gap).max(design.quick_settings.min_height),
    );
    RectF {
        x: (bar.right() - design.panels.edge_inset - w).max(design.panels.viewport_margin),
        y: (bar.bottom() + design.panels.edge_inset)
            .min((win_h - h - design.panels.viewport_margin).max(design.panels.viewport_margin)),
        w,
        h,
    }
}

pub fn sheet_inset(w: f32) -> f32 {
    config::design().shade.margin.min(w * 0.025)
}
pub fn sheet_radius() -> f32 {
    config::design().shape.extra_extra_large
}
pub fn shade_radius() -> f32 {
    if shade_reveals() {
        sheet_radius()
    } else {
        config::design().shape.extra_large
    }
}
pub fn shade_reveals() -> bool {
    android_mode() || (tablet_mode() && config::design().shade.fullscreen)
}
pub fn shade_split(w: f32) -> bool {
    let d = config::design();
    tablet_mode()
        && d.shade.fullscreen
        && w >= d.shade.wide_threshold
        && (w - 2. * sheet_inset(w)).min(d.shade.width) >= 2. * 320. + column_gap()
}
pub fn notification_panel(w: f32, h: f32) -> RectF {
    let left = quick_settings_rect(w, h);
    if shade_split(w) {
        RectF {
            x: left.right() + column_gap(),
            ..left
        }
    } else {
        left
    }
}
pub fn notification_top(w: f32) -> f32 {
    if android_mode() {
        88.
    } else if shade_split(w) {
        2.0 * config::design().statusbar.height
    } else {
        quick_tiles_top()
    }
}
pub fn shade_contains(w: f32, h: f32, pos: Point<f64, Logical>) -> bool {
    quick_settings_rect(w, h).contains_rounded(pos, shade_radius())
        || (shade_split(w) && notification_panel(w, h).contains_rounded(pos, shade_radius()))
}

/// Drawing and hit testing use the same slot. A hidden tile has no target.
pub fn quick_setting_tile(rect: RectF, action: QuickAction) -> Option<RectF> {
    quick_setting_positions(rect)(action)
}

/// Resolve the packed rows once for a whole paint or hit-test pass.
pub(in crate::shell) fn quick_setting_positions(
    rect: RectF,
) -> impl Fn(QuickAction) -> Option<RectF> {
    let design = config::design();
    let packed = (design.navigation.mode == "android").then(|| android_tile_slots(rect));
    move |action| {
        let slot = match design.navigation.mode.as_str() {
            "smart_dock" => design.smart_dock.tiles.iter().position(|&a| a == action)?,
            "android" => design.android.tiles.iter().position(|&a| a == action)?,
            _ if matches!(action, QuickAction::DarkMode | QuickAction::Quiet) => return None,
            "tablet" => match action {
                QuickAction::Wifi => 0,
                QuickAction::Bluetooth => 1,
                QuickAction::Settings => 2,
                QuickAction::NightLight => 3,
                QuickAction::ReduceMotion => 4,
                QuickAction::Brightness
                | QuickAction::Sound
                | QuickAction::DarkMode
                | QuickAction::Quiet => return None,
            },
            _ if action == QuickAction::Sound => return None,
            _ => quick_action_index(action),
        };
        Some(
            packed
                .as_ref()
                .map_or_else(|| tile_slot(rect, slot), |slots| slots[slot]),
        )
    }
}

/// Row, column and span in half-cells. Both the shade and its in-place
/// editor place Style after the last visible action.
pub(in crate::shell) fn pack_tiles<'a>(
    tiles: &'a [QuickAction],
    compact: &'a [QuickAction],
    columns: usize,
) -> impl Iterator<Item = (usize, usize, usize)> + Clone + 'a {
    let (mut row, mut col) = (0, 0);
    (0..=tiles.len()).map(move |i| {
        let span = if tiles.get(i).is_none_or(|action| compact.contains(action)) {
            1
        } else {
            2
        };
        if col + span > columns {
            row += 1;
            col = 0;
        }
        let slot = (row, col, span);
        col += span;
        slot
    })
}

pub(in crate::shell) fn android_tile_slots(rect: RectF) -> [RectF; 8] {
    let d = config::design();
    let q = &d.quick_settings;
    let a = &d.android;
    let padding = q.padding.min(rect.w * 0.18);
    let gap = q.tile_gap.min(rect.w * 0.08);
    let columns = 2 * quick_columns(rect.w);
    let cell = ((rect.w - 2. * padding + gap) / columns as f32 - gap).max(1.);
    let mut slots = [rect; 8];
    let mut has_tool = [false; 8];
    let mut row = 0;
    for (slot, (line, col, span)) in
        slots
            .iter_mut()
            .zip(pack_tiles(&a.tiles, &a.compact_tiles, columns))
    {
        row = line;
        has_tool[row] |= span == 1;
        slot.x = rect.x + padding + col as f32 * (cell + gap);
        slot.w = span as f32 * (cell + gap) - gap;
        slot.y = row as f32;
    }
    let rows = row + 1;
    let top = quick_tiles_top();
    let available = rect.h - top - q.padding - row as f32 * gap;
    // Keep an extra label line on rows with compact actions. Clamp before
    // scrolling so painting a taller backing texture cannot move a target.
    let min_height = |tool| if tool { 98. } else { 86. };
    let minimum: f32 = has_tool[..rows].iter().copied().map(min_height).sum();
    let extra = ((available - minimum) / rows as f32).max(0.);
    let mut heights = [0.; 8];
    let mut offsets = [0.; 8];
    let mut y = rect.y + top;
    for i in 0..rows {
        let cap = if has_tool[i] {
            q.tile_height + 28.
        } else {
            q.tile_height
        };
        heights[i] = min_height(has_tool[i]) + extra.min((cap - min_height(has_tool[i])).max(0.));
        offsets[i] = y;
        y += heights[i] + gap;
    }
    for slot in slots.iter_mut().take(a.tiles.len() + 1) {
        let i = slot.y as usize;
        // A 157.5 px source resampled to 158 px softens the tool label
        // even at rest. Round shared edges instead of accumulating integer
        // cell widths across the row. Input uses these same bounds.
        let right = slot.right().round();
        slot.x = slot.x.round();
        slot.w = (right - slot.x).max(1.);
        slot.y = offsets[i].round();
        slot.h = ((offsets[i] + heights[i]).round() - slot.y).max(1.);
    }
    slots
}

pub(in crate::shell) fn tile_slot(rect: RectF, index: usize) -> RectF {
    let design = config::design();
    let columns = quick_columns(rect.w);
    if android_mode() {
        return android_tile_slots(rect)[index];
    }
    let tile_w = ((rect.w
        - 2.0 * design.quick_settings.padding
        - (columns - 1) as f32 * design.quick_settings.tile_gap)
        / columns as f32)
        .max(1.0);
    let tile_h = design.quick_settings.tile_height;
    let x = rect.x
        + design.quick_settings.padding
        + (index % columns) as f32 * (tile_w + design.quick_settings.tile_gap);
    let y = rect.y
        + quick_tiles_top()
        + (index / columns) as f32 * (tile_h + design.quick_settings.tile_gap);
    RectF {
        x,
        y,
        w: tile_w,
        h: tile_h,
    }
}

/// Screen rectangle of one quick-settings tile at rest.
pub fn quick_setting_tile_rect(win_w: f32, win_h: f32, action: QuickAction) -> Option<RectF> {
    quick_setting_tile(quick_settings_rect(win_w, win_h), action)
}

pub fn quick_settings_hit(win_w: f32, win_h: f32, pos: Point<f64, Logical>) -> Option<QuickAction> {
    let rect = quick_settings_rect(win_w, win_h);
    let position = quick_setting_positions(rect);
    crate::shell::quick_settings::tiles()
        .find_map(|(_, _, action)| position(action)?.contains(pos).then_some(action))
}

pub fn palette_columns(width: f32) -> usize {
    if width < 480.0 {
        2
    } else {
        3
    }
}

/// Palette chip rectangle inside the sheet.
pub fn palette_chip_rect_in(rect: RectF, index: usize) -> RectF {
    let design = crate::config::design();
    let columns = palette_columns(rect.w);
    let cw = (rect.w
        - 2.0 * design.quick_settings.chip_margin
        - (columns - 1) as f32 * design.quick_settings.chip_gap)
        / columns as f32;
    let col = index % columns;
    let row = index / columns;
    RectF {
        x: rect.x
            + design.quick_settings.chip_margin
            + col as f32 * (cw + design.quick_settings.chip_gap),
        y: rect.y
            + palette_top(rect.w)
            + row as f32 * (design.quick_settings.chip_height + design.quick_settings.chip_gap),
        w: cw,
        h: design.quick_settings.chip_height,
    }
}

/// Palette chip rectangle in screen space, or `None` when the sheet is too
/// short for this row (clamped height on small outputs).
pub fn palette_chip_rect(win_w: f32, win_h: f32, index: usize) -> Option<RectF> {
    let rect = quick_settings_rect(win_w, win_h);
    let chip = palette_chip_rect_in(rect, index);
    (chip.bottom() <= rect.bottom() - crate::config::design().quick_settings.chip_bottom_gap)
        .then_some(chip)
}

pub fn palette_chip_hit(win_w: f32, win_h: f32, pos: Point<f64, Logical>) -> Option<usize> {
    (0..VARIANTS.len())
        .find(|&i| palette_chip_rect(win_w, win_h, i).is_some_and(|rect| rect.contains(pos)))
}

/// Draw a Material 3 switch whose handle is driven by a spring (`t` may
pub fn brightness_track(win_w: f32) -> RectF {
    let design = crate::config::design();
    let card = brightness_popup(win_w);
    let left = card.x + design.brightness.track_left;
    let right = card.right() - design.brightness.track_right;
    RectF {
        x: left,
        y: card.y,
        w: (right - left).max(1.0),
        h: card.h,
    }
}

pub fn brightness_hit(win_w: f32, pos: Point<f64, Logical>) -> Option<f32> {
    let card = brightness_popup(win_w);
    if !card.contains(pos) {
        return None;
    }
    let track = brightness_track(win_w);
    let t = ((pos.x as f32 - track.x) / track.w).clamp(0.0, 1.0);
    Some(BRIGHTNESS_MIN + t * (BRIGHTNESS_MAX - BRIGHTNESS_MIN))
}

/// Connection pages have no clock hero or brightness slider.
pub fn connection_content_top() -> f32 {
    if tablet_mode() {
        (config::design().quick_settings.subtitle_y + 48.0).max(112.0)
    } else {
        quick_tiles_top()
    }
}

pub fn quick_tiles_top() -> f32 {
    let d = config::design();
    if android_mode() {
        let (y, height) = shade_controls::level_dimensions();
        d.shade
            .header_height
            .max(y + 2. * height + shade_controls::LEVEL_GAP + d.quick_settings.tile_gap)
    } else if tablet_mode() {
        d.shade
            .header_height
            .max(d.shade.brightness_y + d.shade.brightness_height + d.quick_settings.tile_gap)
    } else {
        d.quick_settings.tile_top
    }
}
pub fn quick_columns(width: f32) -> usize {
    let d = &config::design().shade;
    if android_mode() {
        let design = config::design();
        let q = &design.quick_settings;
        let fit = ((width - 2. * q.padding + q.tile_gap) / (190. + q.tile_gap)) as usize;
        design.android.tile_columns.min(fit.max(1))
    } else if tablet_mode() && width >= d.wide_threshold {
        d.wide_columns
    } else {
        2
    }
}
/// Keep at least one usable row on short windows. Below this height the
/// two sliders scroll with the tiles and the clock stays in place.
pub fn controls_header(rect: RectF, palette: bool) -> f32 {
    if android_mode() && (palette || rect.h < quick_tiles_top() + 220.) {
        96.
    } else {
        quick_tiles_top()
    }
}

pub fn palette_top(_width: f32) -> f32 {
    let title = if android_mode() {
        96. + personalize::STYLE_HEIGHT
    } else {
        quick_tiles_top()
    };
    title + config::design().quick_settings.palette_title_gap
}
/// The tablet slider owns brightness; Style occupies its former grid slot.
pub fn shade_style_button(rect: RectF) -> RectF {
    let d = &config::design().quick_settings;
    if android_mode() {
        return tile_slot(rect, config::design().android.tiles.len());
    }
    if tablet_mode() {
        return tile_slot(rect, 5);
    }
    RectF {
        x: rect.x + d.padding,
        y: rect.y
            + quick_tiles_top()
            + 6usize.div_ceil(quick_columns(rect.w)) as f32 * (d.tile_height + d.tile_gap),
        w: (rect.w - 2.0 * d.padding).max(1.0),
        h: 56.0,
    }
}
pub fn shade_scroll_max(w: f32, h: f32, inset: f32) -> f32 {
    let card = quick_settings_rect(w, h);
    let end = if smart_dock() {
        tile_slot(card, config::design().smart_dock.tiles.len() - 1).bottom()
    } else {
        shade_style_button(card).bottom()
    };
    (end + inset + config::design().quick_settings.padding - card.bottom()).max(0.0)
}
/// A custom set with only one or two rows should not leave a large empty
/// slab beneath Style. Keep the full viewport for editing and detail pages.
pub(in crate::shell) fn controls_face(panel: RectF) -> RectF {
    let padding = config::design().quick_settings.padding;
    let h = (shade_style_button(panel).bottom() - panel.y + padding).round();
    if panel.h - h > sheet_radius() {
        RectF { h, ..panel }
    } else {
        panel
    }
}
pub fn shade_header_hit(w: f32, h: f32, pos: Point<f64, Logical>) -> Option<TopAction> {
    let r = quick_settings_rect(w, h);
    if !r.contains(pos)
        || pos.y as f32 > r.y + (2.0 * config::design().statusbar.height).min(quick_tiles_top())
    {
        return None;
    }
    if pos.x as f32 > r.right() - config::design().shade.header_button_width {
        Some(TopAction::Power)
    } else if pos.x as f32 > r.right() - 2.0 * config::design().shade.header_button_width {
        Some(TopAction::Clock)
    } else {
        None
    }
}

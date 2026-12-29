//! Android date picker. The 42 visible dates and the navigation buttons
//! share one layout in logical coordinates, including while the panel scales.
use super::*;

const WEEKDAYS_RU: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
const WEEKDAYS_EN: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const MONTHS_RU: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];

impl Calendar {
    pub(super) fn cell_date(&self, index: u8) -> Option<(i32, u32, u32)> {
        if index >= 42 {
            return None;
        }
        self.nearby_date(i32::from(index) + 1 - first_weekday(self.year, self.month) as i32)
    }

    fn nearby_date(&self, mut day: i32) -> Option<(i32, u32, u32)> {
        let (mut year, mut month) = (self.year, self.month);
        let length = days_in_month(year, month) as i32;
        if day <= 0 {
            (year, month) = if month == 1 {
                (year - 1, 12)
            } else {
                (year, month - 1)
            };
            day += days_in_month(year, month) as i32;
        } else if day > length {
            (year, month) = if month == 12 {
                (year + 1, 1)
            } else {
                (year, month + 1)
            };
            day -= length;
        }
        (1..=9999)
            .contains(&year)
            .then_some((year, month, day as u32))
    }
    /// One day or one week, crossing a month boundary when necessary.
    pub(crate) fn step_day(&mut self, days: i32) {
        if let Some((year, month, day)) = self.nearby_date(self.selected().day as i32 + days) {
            self.year = year;
            self.month = month;
            self.selected_day = Some(day);
            self.pressed = None;
        }
    }

    fn selected(&self) -> LocalTime {
        let day = self
            .selected_day
            .unwrap_or(self.now.day)
            .min(days_in_month(self.year, self.month));
        LocalTime {
            year: self.year,
            month: self.month,
            day,
            weekday: (first_weekday(self.year, self.month) + day as usize - 1) % 7,
            ..self.now.clone()
        }
    }
}

// Count civil days so crossing a DST boundary never rounds down to zero.
fn ordinal(year: i32, month: u32, day: u32) -> i32 {
    let y = year - 1;
    let before = 365 * y + y / 4 - y / 100 + y / 400;
    before
        + (1..month)
            .map(|m| days_in_month(year, m) as i32)
            .sum::<i32>()
        + day as i32
}

fn summary(now: &LocalTime, date: &LocalTime) -> String {
    let n = ordinal(date.year, date.month, date.day);
    // ISO week one contains January 4. The Thursday fixes the ISO year.
    let thursday = n + 3 - date.weekday as i32;
    let year = if thursday < ordinal(date.year, 1, 1) {
        date.year - 1
    } else if thursday >= ordinal(date.year + 1, 1, 1) {
        date.year + 1
    } else {
        date.year
    };
    let week = (thursday - ordinal(year, 1, 1)) / 7 + 1;
    let mut label = format!("{} {week}", ui("Week", "Неделя"));
    let delta = n - ordinal(now.year, now.month, now.day);
    if delta == 0 {
        return label;
    }
    let count = delta.abs();
    let relative = match delta {
        1 => ui("Tomorrow", "Завтра").to_owned(),
        -1 => ui("Yesterday", "Вчера").to_owned(),
        _ if android::russian() => {
            let noun = match (count % 100, count % 10) {
                (11..=14, _) => "дней",
                (_, 1) => "день",
                (_, 2..=4) => "дня",
                _ => "дней",
            };
            if delta > 0 {
                format!("Через {count} {noun}")
            } else {
                format!("{count} {noun} назад")
            }
        }
        _ if delta > 0 => format!("In {count} days"),
        _ => format!("{count} days ago"),
    };
    label.push_str(" · ");
    label.push_str(&relative);
    label
}

pub(super) struct Picker {
    card: RectF,
    header: RectF,
    grid: RectF,
    today: RectF,
    prev: RectF,
    next: RectF,
}

impl Picker {
    pub(super) fn new(card: RectF) -> Self {
        let pad = 16f32.min(card.w / 8.).min(card.h / 20.);
        let height = (card.h - 2. * pad).max(1.);
        let header = RectF {
            x: card.x + pad,
            y: card.y + pad,
            w: (card.w - 2. * pad).max(1.),
            h: (height * 0.23).min(134.),
        };
        let side = 48f32.min(height * 0.09).min(header.w / 5.);
        let next = RectF {
            x: header.right() - side,
            y: header.bottom() + pad * 0.75,
            w: side,
            h: side,
        };
        let prev = RectF {
            x: next.x - side - 6.,
            ..next
        };
        let today = RectF {
            x: header.right() - 114f32.min(header.w * 0.34),
            y: card.bottom() - pad - side - pad * 0.5,
            w: 114f32.min(header.w * 0.34),
            h: side,
        };
        let top = next.bottom() + 2.5 * pad;
        let grid = RectF {
            x: header.x,
            y: top,
            w: header.w,
            h: (today.y - 1.25 * pad - top).max(1.),
        };
        Self {
            card,
            header,
            grid,
            today,
            prev,
            next,
        }
    }
    fn cell(&self, index: u8) -> RectF {
        let g = self.grid;
        RectF {
            x: g.x + f32::from(index % 7) * g.w / 7.,
            y: g.y + f32::from(index / 7) * g.h / 6.,
            w: g.w / 7.,
            h: g.h / 6.,
        }
    }
    pub(super) fn hit(&self, pos: Point<f64, Logical>) -> Option<CalendarAction> {
        for (r, action) in [
            (self.prev, CalendarAction::Previous),
            (self.next, CalendarAction::Next),
            (self.today, CalendarAction::Today),
        ] {
            if r.contains(pos) {
                return Some(action);
            }
        }
        if !self.grid.contains(pos) {
            return None;
        }
        (0..42)
            .find(|&i| self.cell(i).contains(pos))
            .map(CalendarAction::Cell)
    }

    pub(super) fn paint(&self, c: &Calendar, s: &mut Surface, fonts: &mut Fonts, t: &Theme) {
        let area = self.card;
        s.shadow_round_rect(
            area.x,
            area.y,
            area.w,
            area.h,
            38.,
            config::design().shadow.spread,
            t.shadow,
        );
        s.fill_round_rect(area.x, area.y, area.w, area.h, 38., t.surface_container_low);
        let weekdays = if android::russian() {
            WEEKDAYS_RU
        } else {
            WEEKDAYS_EN
        };
        self.paint_header(&c.now, s, fonts, t, weekdays[c.now.weekday]);

        let month = if android::russian() {
            MONTHS_RU
        } else {
            MONTHS
        }[(c.month - 1) as usize];
        let caption = format!("{month} {}", c.year);
        let x = self.grid.x + 12.;
        let title = fit_text(fonts, material::title(), &caption, self.prev.x - x - 8.);
        fonts.draw_text_role(
            s,
            x,
            self.prev.y + (self.prev.h - 26.) / 2.,
            material::title(),
            &title,
            t.on_surface,
        );
        for (r, action, icon) in [
            (self.prev, CalendarAction::Previous, "chevron_left"),
            (self.next, CalendarAction::Next, "chevron_right"),
        ] {
            let down = c.pressed == Some(action);
            let (bg, ink) = if down {
                (t.primary, t.on_primary)
            } else {
                (t.surface_container_highest, t.on_surface)
            };
            s.fill_round_rect(r.x, r.y, r.w, r.h, if down { 14. } else { r.h / 2. }, bg);
            fonts.draw_icon_centered(s, r.x + r.w / 2., r.y + r.h / 2., icon, 26., ink);
        }
        let selected = c.selected();
        for index in 0..42 {
            let r = self.cell(index);
            let (cx, cy) = (r.x + r.w / 2., r.y + r.h / 2.);
            let weekend = index % 7 >= 5;
            if index < 7 {
                let ink = if weekend {
                    t.tertiary
                } else {
                    t.on_surface_variant
                };
                fonts.draw_text_centered(
                    s,
                    (cx, r.y - 17.),
                    material::label(),
                    weekdays[index as usize],
                    ink,
                );
            }
            let Some((year, month, day)) = c.cell_date(index) else {
                continue;
            };
            let now = &c.now;
            let today = (year, month, day) == (now.year, now.month, now.day);
            let active = month == c.month && day == selected.day;
            let down = c.pressed == Some(CalendarAction::Cell(index));
            let radius = (r.h.min(r.w) / 2. - 2.).max(1.);
            let ink = if down || active {
                let (bg, ink) = if down {
                    (t.secondary_container, t.on_secondary_container)
                } else {
                    (t.primary, t.on_primary)
                };
                s.fill_round_rect(
                    cx - radius,
                    cy - radius,
                    2. * radius,
                    2. * radius,
                    if down { radius * 0.5 } else { radius },
                    bg,
                );
                ink
            } else if today {
                s.stroke_round_rect(
                    cx - radius,
                    cy - radius,
                    2. * radius,
                    2. * radius,
                    radius,
                    1.8,
                    t.primary,
                );
                t.primary
            } else if month != c.month {
                t.outline
            } else if weekend {
                t.tertiary
            } else {
                t.on_surface
            };
            fonts.draw_text_centered(
                s,
                (cx, cy),
                TextStyle::title_medium(),
                &day.to_string(),
                ink,
            );
        }
        let b = self.today;
        let down = c.pressed == Some(CalendarAction::Today);
        let (bg, ink) = if down {
            (t.primary, t.on_primary)
        } else {
            (t.primary_container, t.on_primary_container)
        };
        s.fill_round_rect(b.x, b.y, b.w, b.h, if down { 14. } else { b.h / 2. }, bg);
        fonts.draw_text_centered(
            s,
            (b.x + b.w / 2., b.y + b.h / 2.),
            TextStyle::title_medium(),
            ui("Today", "Сегодня"),
            ink,
        );

        let width = b.x - x - 10.;
        let date = fit_text(
            fonts,
            TextStyle::title_medium(),
            &android::date(&selected),
            width,
        );
        let relative = fit_text(fonts, material::label(), &summary(&c.now, &selected), width);
        fonts.draw_text_role(s, x, b.y, TextStyle::title_medium(), &date, t.on_surface);
        fonts.draw_text_role(s, x, b.y + 25., material::label(), &relative, t.primary);
    }

    fn paint_header(
        &self,
        now: &LocalTime,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        weekday: &str,
    ) {
        let r = self.header;
        s.fill_round_rect(r.x, r.y, r.w, r.h, 26., t.primary_container);
        let radius = (r.h * 0.42).min(r.w * 0.19);
        let (cx, cy) = (r.right() - radius - 16., r.y + r.h / 2.);
        let x = r.x + 22.;
        let w = (cx - radius - x - 8.).max(1.);
        let time_size = 64f32.min(w / 2.6).min(r.h * 0.55).max(1.);
        let clock = TextStyle {
            size: time_size,
            line_height: time_size * 1.1,
            ..TextStyle::title_medium()
        };
        fonts.draw_text_role(
            s,
            x - 2.,
            cy - time_size * 0.8,
            clock,
            &now.text(),
            t.on_primary_container,
        );
        let zone = fit_text(fonts, material::label(), &now.zone, w - 25.);
        fonts.draw_icon_centered(
            s,
            x + 9.,
            cy + r.h * 0.265,
            "public",
            18.,
            t.on_primary_container,
        );
        fonts.draw_text_role(
            s,
            x + 25.,
            cy + r.h * 0.265 - 9.,
            material::label(),
            &zone,
            t.on_primary_container,
        );
        if radius < 34. {
            return;
        }
        // Scalloped date medallion. The calendar grid can be on a different month.
        let mut path = PathBuilder::new();
        for i in 0..=240 {
            let a = i as f32 * std::f32::consts::TAU / 240.;
            let l = radius * (0.95 + 0.05 * (12. * a).cos());
            let (x, y) = (cx + l * a.cos(), cy + l * a.sin());
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        path.close();
        s.fill_path(&path.finish().unwrap(), t.tertiary);
        fonts.draw_text_centered(
            s,
            (cx, cy - radius * 0.36),
            material::label(),
            weekday,
            t.on_tertiary,
        );
        fonts.draw_text_centered(
            s,
            (cx, cy + radius * 0.2),
            TextStyle {
                size: radius * 0.69,
                line_height: radius * 0.8,
                ..TextStyle::title_medium()
            },
            &now.day.to_string(),
            t.on_tertiary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_calendar_full_hd() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let mut now = LocalTime {
            year: 2026,
            month: 12,
            day: 31,
            weekday: 3,
            hour: 23,
            minute: 59,
            second: 58,
            zone: "UTC".into(),
        };
        shell.update_time(now.clone());
        shell.set_calendar_open(true);
        let placement = shell.calendar_placement(w, h);
        let picker = Picker::new(placement.source);
        let hit = |r: RectF| {
            let rect = placement.map_rect(r);
            let point = (
                f64::from(rect.x + rect.w / 2.),
                f64::from(rect.y + rect.h / 2.),
            )
                .into();
            calendar_hit(w, h, placement.unmap(point)).unwrap()
        };
        for i in 0..42 {
            assert_eq!(hit(picker.cell(i)), CalendarAction::Cell(i));
        }
        assert_eq!(hit(picker.prev), CalendarAction::Previous);
        assert_eq!(hit(picker.next), CalendarAction::Next);
        shell.calendar.navigate(hit(picker.cell(32)));
        let selected = shell.calendar.selected();
        assert_eq!((selected.year, selected.month, selected.day), (2027, 1, 1));
        assert_eq!(summary(&now, &selected), "Week 53 · Tomorrow");
        shell.calendar.step_day(-1);
        assert_eq!(shell.calendar.selected(), now);
        shell.calendar.step_day(7);
        let date = shell.calendar.selected();
        assert_eq!((date.year, date.month, date.day), (2027, 1, 7));

        let mut fonts = Fonts::load().unwrap();
        let t = spec.light();
        let raster = |s: &mut Shell, f: &mut Fonts| {
            s.render_calendar(&t, f, w, h, None);
            s.calendar_layer
                .as_ref()
                .unwrap()
                .surface
                .pixmap
                .data()
                .as_ptr()
        };
        let before = raster(&mut shell, &mut fonts);
        now.second += 1;
        assert!(!shell.update_time(now.clone()));
        assert_eq!(before, raster(&mut shell, &mut fonts));
        shell.calendar.navigate(hit(picker.today));
        assert_eq!(shell.calendar.selected(), now);
        assert_ne!(before, raster(&mut shell, &mut fonts));
        shell.calendar.navigate(hit(picker.cell(0)));
        let selected = shell.calendar.selected();
        assert_eq!(
            (selected.year, selected.month, selected.day),
            (2026, 11, 30)
        );
        assert_eq!(summary(&now, &selected), "Week 49 · 31 days ago");
    }
}

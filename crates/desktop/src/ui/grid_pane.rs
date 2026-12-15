//! Grid properties as sections, the same in the pane of a selected grid
//! and in the window of a new one: coordinates, labels, line extensions,
//! origin, magnetic grid planes, line colour, label size and colour.
use crate::interaction::tools::GridSpec;
use eframe::egui;
use open_bim_model::GridSettings;

fn text(ui: &mut egui::Ui, label: &str, value: &mut String) {
    let l = ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(super::property_pane::field_width(ui)))
        .labelled_by(l.id);
    ui.end_row();
}

fn colour(ui: &mut egui::Ui, label: &str, rgb: &mut [u8; 3]) {
    let l = ui.label(label);
    ui.horizontal(|ui| {
        ui.label(format!("{} {} {}", rgb[0], rgb[1], rgb[2]));
        ui.color_edit_button_srgb(rgb).labelled_by(l.id);
    });
    ui.end_row();
}

fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    super::property_pane::section(title)
        .default_open(true)
        .show(ui, |ui| {
            super::property_pane::rows(ui, ("grid section", title), body);
        });
}

/// All grid sections; edits go to `spec` and `settings`.
pub fn sections(ui: &mut egui::Ui, spec: &mut GridSpec, settings: &mut GridSettings) {
    section(ui, "Координаты", |ui| {
        text(ui, "X", &mut spec.x);
        text(ui, "Y", &mut spec.y);
        text(ui, "Z", &mut spec.z);
    });
    ui.small("«0 4*6000» — первая линия в начале и четыре шага по 6000 мм; Z — отметки уровней");
    spans(ui, "X", &mut spec.x, &spec.labels_x);
    spans(ui, "Y", &mut spec.y, &spec.labels_y);
    if let Err(e) = crate::interaction::tools::elevations(&spec.z)
        .and_then(|v| crate::interaction::tools::level_labels(&spec.labels_z, &v))
    {
        ui.colored_label(ui.visuals().error_fg_color, format!("Z · {e}"));
    }
    section(ui, "Подписи", |ui| {
        text(ui, "X", &mut spec.labels_x);
        text(ui, "Y", &mut spec.labels_y);
        text(ui, "Z", &mut spec.labels_z);
    });
    super::property_pane::section("Выступающие части линий")
        .default_open(true)
        .show(ui, |ui| {
            let [left, right, bottom, top] = &mut spec.extension;
            egui::Grid::new("grid extensions")
                .num_columns(3)
                .show(ui, |ui| {
                    ui.label("");
                    ui.label("Слева/снизу, мм");
                    ui.label("Справа/сверху, мм");
                    ui.end_row();
                    for (axis, low, high) in [("X", left, right), ("Y", bottom, top)] {
                        let l = ui.label(axis);
                        ui.add(egui::TextEdit::singleline(low).desired_width(80.))
                            .labelled_by(l.id);
                        ui.add(egui::TextEdit::singleline(high).desired_width(80.))
                            .labelled_by(l.id);
                        ui.end_row();
                    }
                });
        });
    section(ui, "Начало координат", |ui| {
        let [x, y, z] = &mut spec.origin;
        text(ui, "X, мм", x);
        text(ui, "Y, мм", y);
        text(ui, "Z, мм", z);
    });
    section(
        ui,
        "Магнитная плоскость сетки",
        |ui| {
            let l = ui.label("Магнитные");
            egui::ComboBox::new("grid magnetic", "")
                .selected_text(if settings.magnetic { "Да" } else { "Нет" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.magnetic, true, "Да");
                    ui.selectable_value(&mut settings.magnetic, false, "Нет");
                })
                .response
                .labelled_by(l.id)
                .on_hover_text(
                    "Концы балок и колонн на линиях сетки следуют за линиями при изменении сетки",
                );
            ui.end_row();
        },
    );
    section(ui, "Цвет сетки", |ui| {
        colour(ui, "Цвет", &mut settings.color)
    });
    section(
        ui,
        "Размер и цвет шрифта подписи",
        |ui| {
            let l = ui.label("Размер шрифта");
            ui.add(egui::DragValue::new(&mut settings.label_size).range(6.0..=48.0))
                .labelled_by(l.id);
            ui.end_row();
            colour(ui, "Цвет текста", &mut settings.label_color);
        },
    );
}

/// Edit a spacing, keeping the offset of the first axis and all other spacings.
fn change_span(values: &[f64], index: usize, step: f64, all: bool) -> Result<String, String> {
    use crate::interaction::tools::coordinates;
    if !step.is_finite() || step <= 0. || index >= values.len().saturating_sub(1) {
        return Err("Укажите положительный шаг в мм".into());
    }
    let mut fields = vec![values[0].to_string()];
    for (i, pair) in values.windows(2).enumerate() {
        fields.push(
            if all || i == index {
                step
            } else {
                pair[1] - pair[0]
            }
            .to_string(),
        );
    }
    let result = fields.join(" ");
    coordinates(&result)?;
    Ok(result)
}

fn spans(ui: &mut egui::Ui, axis: &str, raw: &mut String, labels: &str) {
    use crate::interaction::tools;
    let values = match tools::coordinates(raw) {
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("{axis} · {e}"));
            return;
        }
    };
    let names = match tools::labels(labels, values.len()) {
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("{axis} · {e}"));
            return;
        }
    };
    if values.len() < 2 {
        return;
    }
    let total = values[values.len() - 1] - values[0];
    ui.push_id(axis, |ui| {
        ui.collapsing(
            format!("{axis} · {} прол. · {total:.2} мм", values.len() - 1),
            |ui| {
                ui.small("При изменении шага следующие оси сместятся. Размеры в мм.");
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(30.), 26.),
                    egui::Sense::hover(),
                );
                let stroke = egui::Stroke::new(1.5, ui.visuals().hyperlink_color);
                ui.painter().hline(rect.x_range(), rect.center().y, stroke);
                for v in &values {
                    let x = rect.left() + rect.width() * ((v - values[0]) / total) as f32;
                    ui.painter().vline(x, rect.y_range(), stroke);
                }
                egui::ScrollArea::vertical()
                    .max_height(168.)
                    .show(ui, |ui| {
                        for (i, pair) in values.windows(2).enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("{}–{}", names[i], names[i + 1]));
                                let mut step = pair[1] - pair[0];
                                let changed = ui
                                    .add(
                                        egui::DragValue::new(&mut step)
                                            .speed(10.)
                                            .range(0.001..=1e8)
                                            .max_decimals(3),
                                    )
                                    .changed();
                                let all = ui
                                    .small_button("На все")
                                    .on_hover_text("Задать этот шаг всем пролётам направления")
                                    .clicked();
                                if changed || all {
                                    match change_span(&values, i, step, all) {
                                        Ok(line) => *raw = line,
                                        Err(e) => {
                                            ui.colored_label(ui.visuals().error_fg_color, e);
                                        }
                                    }
                                }
                            });
                        }
                    });
            },
        );
    });
}

#[cfg(test)]
mod span_tests {
    use super::change_span;
    use crate::interaction::tools::coordinates;
    #[test]
    fn single_and_uniform_spacing_keep_origin() {
        let v = coordinates("-500 3*6000").unwrap();
        let edit = |all| coordinates(&change_span(&v, 1, 7500., all).unwrap()).unwrap();
        assert_eq!(edit(false), [-500., 5500., 13000., 19000.]);
        assert_eq!(edit(true), [-500., 7000., 14500., 22000.]);
        assert!(change_span(&v, 1, 0., false).is_err());
        assert!(change_span(&v, 3, 1., false).is_err());
        assert!(change_span(&v, 0, f64::NAN, false).is_err());
    }
}

//! Formwork quantities shared by the model window, sheets and release CSV.
use crate::{FormPanel, ObjectId, Project, Prop};
use std::collections::{BTreeMap, BTreeSet};

/// Legacy model-window row: panels grouped by size, or props by length.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduleRow {
    pub item: String,
    pub count: usize,
    pub area_m2: f64,
}

pub fn schedule(project: &Project) -> Vec<ScheduleRow> {
    let mut rows = BTreeMap::<String, ScheduleRow>::new();
    let mut add = |item: String, area: f64| {
        let row = rows.entry(item.clone()).or_insert(ScheduleRow {
            item,
            count: 0,
            area_m2: 0.,
        });
        row.count += 1;
        row.area_m2 += area;
    };
    for f in &project.concrete.forms {
        let [w, h] = panel_key(f);
        add(format!("Щит {}x{}", mm(w), mm(h)), f.area_m2());
    }
    for p in &project.concrete.props {
        add(format!("Опора L={}", mm(prop_key(p))), 0.);
    }
    rows.into_values().collect()
}

// The legacy schedule treats sizes as equivalent to the nearest 0.1 mm.
// This is a grouping/display precision, not a fabrication tolerance.
fn decimm(mm: f64) -> i64 {
    (mm * 10.).round() as i64
}

fn panel_key(p: &FormPanel) -> [i64; 2] {
    [decimm(p.width.max(p.height)), decimm(p.width.min(p.height))]
}

fn prop_key(p: &Prop) -> i64 {
    decimm(p.length())
}

fn mm(d: i64) -> String {
    if d % 10 == 0 {
        (d / 10).to_string()
    } else {
        format!("{:.1}", d as f64 / 10.)
    }
}

pub fn format_mm(value: f64) -> String {
    mm(decimm(value))
}

fn area_str(value: f64) -> String {
    format!("{value:.2}").replace('.', ",")
}

/// Hosts that have panels on this sheet. An empty selection means the whole model.
pub fn hosts(project: &Project, objects: &[ObjectId]) -> BTreeSet<ObjectId> {
    let selected: BTreeSet<_> = objects.iter().copied().collect();
    project
        .concrete
        .forms
        .iter()
        .filter(|f| selected.is_empty() || selected.contains(&f.host))
        .map(|f| f.host)
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelRow {
    pub mark: String,
    pub size_mm: [f64; 2],
    pub count: usize,
    pub unit_m2: f64,
    pub total_m2: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PropRow {
    pub mark: String,
    pub length_mm: f64,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkedSchedule {
    pub panels: Vec<PanelRow>,
    pub props: Vec<PropRow>,
    pub by_host: BTreeMap<ObjectId, f64>,
    pub total_m2: f64,
    panel_marks: BTreeMap<[i64; 2], usize>,
    prop_marks: BTreeMap<i64, usize>,
}

pub const PANEL_HEADERS: [&str; 5] = [
    "Марка",
    "Размер, мм",
    "Кол-во",
    "Площадь 1 шт., м²",
    "Площадь, м²",
];
pub const PROP_HEADERS: [&str; 3] = ["Марка", "Длина, мм", "Кол-во"];
pub const AREA_HEADERS: [&str; 2] = ["Деталь", "Площадь, м²"];

impl MarkedSchedule {
    pub fn panel_mark(&self, panel: &FormPanel) -> Option<&str> {
        self.panel_marks
            .get(&panel_key(panel))
            .map(|&i| self.panels[i].mark.as_str())
    }

    pub fn prop_mark(&self, prop: &Prop) -> Option<&str> {
        self.prop_marks
            .get(&prop_key(prop))
            .map(|&i| self.props[i].mark.as_str())
    }

    pub fn panel_cells(&self) -> impl Iterator<Item = [String; 5]> + '_ {
        self.panels.iter().map(|r| {
            let [w, h] = r.size_mm.map(format_mm);
            [
                r.mark.clone(),
                format!("{w}×{h}"),
                r.count.to_string(),
                area_str(r.unit_m2),
                area_str(r.total_m2),
            ]
        })
    }

    pub fn prop_cells(&self) -> impl Iterator<Item = [String; 3]> + '_ {
        self.props
            .iter()
            .map(|r| [r.mark.clone(), format_mm(r.length_mm), r.count.to_string()])
    }

    pub fn area_cells(&self, project: &Project) -> Vec<[String; 2]> {
        let mut rows: Vec<_> = self
            .by_host
            .iter()
            .map(|(&id, &area)| [host_label(project, id), area_str(area)])
            .collect();
        rows.push(["Итого".into(), area_str(self.total_m2)]);
        rows
    }
}

pub fn host_label(project: &Project, id: ObjectId) -> String {
    match project.numbering.get(&id) {
        Some(mark) => format!("{mark} (#{})", id.0),
        None => format!("#{}", id.0),
    }
}

/// Quantities as stored, without rounding area before summation. Marks are
/// global, so a subset drawing uses the same marks as the full release CSV.
pub fn marked_schedule(project: &Project, objects: &[ObjectId]) -> MarkedSchedule {
    let selected = hosts(project, objects);
    let mut result = MarkedSchedule::default();
    let mut panels = BTreeMap::<[i64; 2], (usize, f64)>::new();
    let mut props = BTreeMap::<i64, usize>::new();
    let mut all_panels = BTreeSet::new();
    let mut all_props = BTreeSet::new();
    for p in &project.concrete.forms {
        let key = panel_key(p);
        all_panels.insert(key);
        if selected.contains(&p.host) {
            let area = p.area_m2();
            let acc = panels.entry(key).or_default();
            acc.0 += 1;
            acc.1 += area;
            *result.by_host.entry(p.host).or_default() += area;
            result.total_m2 += area;
        }
    }
    for p in &project.concrete.props {
        let key = prop_key(p);
        all_props.insert(key);
        if selected.contains(&p.host) {
            *props.entry(key).or_default() += 1;
        }
    }
    let mut order: Vec<_> = all_panels.into_iter().collect();
    order.sort_by_key(|&[w, h]| {
        (
            std::cmp::Reverse(i128::from(w) * i128::from(h)),
            std::cmp::Reverse(w),
        )
    });
    for (i, key) in order.into_iter().enumerate() {
        if let Some((count, total_m2)) = panels.remove(&key) {
            result.panel_marks.insert(key, result.panels.len());
            result.panels.push(PanelRow {
                mark: format!("Щ{}", i + 1),
                size_mm: key.map(|v| v as f64 / 10.),
                count,
                unit_m2: total_m2 / count as f64,
                total_m2,
            });
        }
    }
    for (i, key) in all_props.into_iter().enumerate() {
        if let Some(count) = props.remove(&key) {
            result.prop_marks.insert(key, result.props.len());
            result.props.push(PropRow {
                mark: format!("СТ{}", i + 1),
                length_mm: key as f64 / 10.,
                count,
            });
        }
    }
    result
}

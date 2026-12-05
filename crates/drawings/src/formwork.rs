//! Model-driven soffit plans and developed elevations of formed faces.
use crate::{
    Align, DimensionGraphic, Error, Label, LineStyle, Polyline, ViewGraphic,
    tables::{Column, Row, Table},
};
use open_bim_model::{
    Drawing, DrawingKind, FormPanel, ObjectId, Project, Prop, STANDARD_SCALES, SheetSize,
    formwork::{self, MarkedSchedule},
};
use std::collections::{BTreeMap, BTreeSet};

const TABLE_W: f64 = 184.;
pub const TITLE: &str = "Схема раскладки щитов опалубки";

#[derive(Debug)]
pub struct Face<'a> {
    pub host: ObjectId,
    pub plan: bool,
    pub panels: Vec<&'a FormPanel>,
    /// Sum of actual panel areas, not paper projections or rounded rows.
    pub area_m2: f64,
    origin: [f64; 3],
    axis: [[f64; 3]; 2],
}

impl Face<'_> {
    fn project(&self, point: [f64; 3]) -> [f64; 2] {
        let v = std::array::from_fn(|i| point[i] - self.origin[i]);
        self.axis.map(|u| dot(v, u))
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt();
    a.map(|x| x / len)
}

/// Each host/plane is drawn once. Non-parallel and opposite planes never
/// share a view, even when their plan projections overlap.
pub fn faces<'a>(project: &'a Project, objects: &[ObjectId]) -> Vec<Face<'a>> {
    let shown = formwork::hosts(project, objects);
    let mut faces: BTreeMap<_, Face<'a>> = BTreeMap::new();
    for p in project
        .concrete
        .forms
        .iter()
        .filter(|p| shown.contains(&p.host))
    {
        let cross = crate::cross(p.u, p.v);
        if dot(cross, cross) < 1e-12 {
            continue;
        }
        let mut n = unit(cross);
        let dominant = (0..3)
            .max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
            .unwrap();
        if n[dominant] < 0. {
            n = n.map(|x| -x);
        }
        // Bucket numerical noise only; this does not change model geometry.
        let key = (
            p.host,
            n.map(|v| (v * 1e8).round() as i64),
            (dot(p.origin.0, n) * 1e5).round() as i64,
        );
        let face = faces.entry(key).or_insert_with(|| {
            let plan = n[2].abs() > 0.5;
            let axis = if plan {
                if project.concrete_type(p.host) == Some("beam") {
                    let u = unit([p.u[0], p.u[1], 0.]);
                    [u, [-u[1], u[0], 0.]]
                } else {
                    [[1., 0., 0.], [0., 1., 0.]]
                }
            } else {
                let u = unit([-n[1], n[0], 0.]);
                [u, crate::cross(n, u)]
            };
            Face {
                host: p.host,
                plan,
                panels: Vec::new(),
                area_m2: 0.,
                origin: p.origin.0,
                axis,
            }
        });
        face.panels.push(p);
        face.area_m2 += p.area_m2();
    }
    let mut result: Vec<_> = faces.into_values().collect();
    result.sort_by_key(|f| (!f.plan, f.host));
    result
}

fn table<const N: usize>(
    title: &str,
    headers: [&str; N],
    widths: [f64; N],
    rows: impl IntoIterator<Item = [String; N]>,
) -> Table {
    Table {
        title: Some(title.into()),
        columns: headers
            .into_iter()
            .zip(widths)
            .map(|(title, width)| Column {
                title: title.into(),
                width,
                align: Align::Middle,
            })
            .collect(),
        groups: Vec::new(),
        header: 15.,
        name_column: 0,
        rows: rows
            .into_iter()
            .map(|cells| Row::Cells(Vec::from(cells)))
            .collect(),
    }
}

fn tables(project: &Project, rows: &MarkedSchedule) -> [Table; 3] {
    [
        table(
            "Ведомость щитов",
            formwork::PANEL_HEADERS,
            [22., 38., 22., 51., 51.],
            rows.panel_cells(),
        ),
        table(
            "Ведомость стоек",
            formwork::PROP_HEADERS,
            [40., 72., 72.],
            rows.prop_cells(),
        ),
        table(
            "Площадь опалубки по деталям",
            formwork::AREA_HEADERS,
            [108., 76.],
            rows.area_cells(project),
        ),
    ]
}

fn line(points: impl Into<Vec<[f64; 2]>>, style: LineStyle, host: Option<ObjectId>) -> Polyline {
    Polyline {
        points: points.into(),
        style,
        object: host,
    }
}

fn label(position: [f64; 2], text: String, align: Align, host: Option<ObjectId>) -> Label {
    Label {
        position,
        text,
        height: crate::TEXT_HEIGHT,
        align,
        rotation: 0.,
        object: host,
        lost: false,
    }
}

#[derive(Default)]
pub(crate) struct Content {
    pub views: Vec<ViewGraphic>,
    pub dimensions: Vec<DimensionGraphic>,
    pub lines: Vec<Polyline>,
    pub labels: Vec<Label>,
}

struct Plot<'a> {
    face: &'a Face<'a>,
    rects: Vec<[[f64; 2]; 4]>,
    props: Vec<(&'a Prop, [f64; 2])>,
    min: [f64; 2],
    max: [f64; 2],
}

impl<'a> Plot<'a> {
    fn new(face: &'a Face<'a>, props: impl Iterator<Item = &'a Prop>) -> Self {
        let rects: Vec<_> = face
            .panels
            .iter()
            .map(|p| p.corners().map(|c| face.project(c.0)))
            .collect();
        let props: Vec<_> = props.map(|p| (p, face.project(p.top.0))).collect();
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in rects
            .iter()
            .flatten()
            .copied()
            .chain(props.iter().map(|p| p.1))
        {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        Self {
            face,
            rects,
            props,
            min,
            max,
        }
    }

    fn extent(&self, scale: f64) -> [f64; 2] {
        std::array::from_fn(|i| (self.max[i] - self.min[i]) / scale)
    }
}

/// Dimension a real model span along one paper axis using ticks and extension lines.
fn dimension(
    out: &mut Vec<DimensionGraphic>,
    view: u32,
    host: ObjectId,
    axis: usize,
    mut ends: [[f64; 2]; 2],
    offset: f64,
    value: f64,
) {
    if value <= 1e-8 {
        return;
    }
    let across = 1 - axis;
    let base = ends[0][across];
    let at = base + offset;
    let mut lines = Vec::new();
    let tick = if offset < 0. { -1. } else { 1. };
    for p in &mut ends {
        let from = *p;
        p[across] = at;
        let mut tail = *p;
        tail[across] += tick * 2.;
        lines.push(line([from, tail], LineStyle::Thin, None));
        lines.push(line(
            [[p[0] - 1., p[1] - 1.], [p[0] + 1., p[1] + 1.]],
            LineStyle::Thin,
            None,
        ));
    }
    lines.push(line(ends, LineStyle::Thin, None));
    let mut pos = [
        (ends[0][0] + ends[1][0]) / 2.,
        (ends[0][1] + ends[1][1]) / 2.,
    ];
    pos[across] += 1.3;
    let mut text = label(pos, formwork::format_mm(value), Align::Middle, None);
    if axis == 1 {
        text.rotation = 90.;
    }
    out.push(DimensionGraphic {
        id: out.len() as u32 + 1,
        view,
        values_mm: vec![value],
        objects: vec![host],
        lost: false,
        lines,
        labels: vec![text],
    });
}

fn draw_plot(
    plot: &Plot<'_>,
    rows: &MarkedSchedule,
    view: u32,
    name: String,
    low: [f64; 2],
    scale: f64,
    out: &mut Content,
) {
    let hp = Some(plot.face.host);
    let at = |v: [f64; 2]| std::array::from_fn(|i| low[i] + (v[i] - plot.min[i]) / scale);
    let hi = at(plot.max);
    let mut lines = Vec::new();
    let scale_text = if scale >= 1. {
        format!("1:{}", formwork::format_mm(scale))
    } else {
        format!("{}:1", formwork::format_mm(1. / scale))
    }
    .replace('.', ",");
    let mut labels = vec![label(
        [low[0], hi[1] + 13.],
        format!("{name} · {scale_text}"),
        Align::Start,
        hp,
    )];
    for (corners, panel) in plot.rects.iter().zip(&plot.face.panels) {
        let [a, b, c, d] = corners.map(at);
        lines.push(line([a, b, c, d, a], LineStyle::Visible, hp));
        if let Some(mark) = rows.panel_mark(panel) {
            let mut centre = [(a[0] + c[0]) / 2., (a[1] + c[1]) / 2.];
            // Leave room for the text above very thin edge panels.
            if [a[1], b[1], c[1], d[1]]
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max)
                - [a[1], b[1], c[1], d[1]]
                    .into_iter()
                    .fold(f64::INFINITY, f64::min)
                < 3.
            {
                centre[1] += 2.;
            }
            labels.push(label(centre, mark.into(), Align::Middle, hp));
        }
    }
    for (prop, uv) in &plot.props {
        let p = at(*uv);
        lines.push(crate::conventions::circle(p, 1.25, LineStyle::Thin));
        lines.push(line(
            [[p[0] - 1.6, p[1]], [p[0] + 1.6, p[1]]],
            LineStyle::Thin,
            None,
        ));
        lines.push(line(
            [[p[0], p[1] - 1.6], [p[0], p[1] + 1.6]],
            LineStyle::Thin,
            None,
        ));
        if let Some(mark) = rows.prop_mark(prop) {
            labels.push(label(
                [p[0] + 1.5, p[1] - 3.],
                mark.into(),
                Align::Start,
                hp,
            ));
        }
    }
    for axis in 0..2 {
        let across = 1 - axis;
        let mut end = low;
        end[axis] = hi[axis];
        dimension(
            &mut out.dimensions,
            view,
            plot.face.host,
            axis,
            [low, end],
            -5.,
            plot.max[axis] - plot.min[axis],
        );
        // Use the outermost populated row, with both points on that row.
        let mut points: Vec<_> = plot.props.iter().map(|p| p.1).collect();
        points.sort_by(|a, b| b[across].total_cmp(&a[across]));
        if let Some(first) = points.first().copied() {
            points.retain(|p| (p[across] - first[across]).abs() <= 1e-5);
            points.sort_by(|a, b| a[axis].total_cmp(&b[axis]));
            points.dedup_by(|a, b| (a[axis] - b[axis]).abs() <= 1e-5);
            for w in points.windows(2) {
                let a = at(w[0]);
                let b = at(w[1]);
                dimension(
                    &mut out.dimensions,
                    view,
                    plot.face.host,
                    axis,
                    [a, b],
                    hi[across] - a[across] + 5.,
                    w[1][axis] - w[0][axis],
                );
            }
        }
    }
    out.views.push(ViewGraphic {
        id: view,
        name,
        scale,
        bounds: [low, hi],
        lines,
        labels,
    });
}

pub(crate) fn content(
    project: &Project,
    drawing: &Drawing,
    objects: &[ObjectId],
    reserve: [f64; 4],
) -> Result<Content, Error> {
    let sheets = faces(project, objects);
    if sheets.is_empty() {
        return Err("Для схемы раскладки сначала создайте щиты опалубки".into());
    }
    let rows = formwork::marked_schedule(project, objects);
    let size = drawing.sheet_mm();
    let scale = drawing.scale;
    let mut out = Content::default();
    let tab_x = size[0] - crate::MARGIN - TABLE_W;
    let mut y = size[1] - crate::MARGIN - 10.;
    for t in tables(project, &rows) {
        let d = t.draw([tab_x, y]);
        y -= d.size[1] + 14.;
        out.lines.extend(d.lines);
        out.labels.extend(d.labels);
    }
    let settings: BTreeSet<_> = sheets
        .iter()
        .flat_map(|f| &f.panels)
        .filter_map(|p| p.source_size_mm)
        .map(|d| d.map(formwork::format_mm))
        .collect();
    let mut notes = Vec::new();
    notes.push("Общие указания: ГОСТ 34329-2017.".into());
    notes.push("Схема не заменяет ППР и расчёт опалубки.".into());
    notes.extend(
        settings
            .into_iter()
            .map(|[a, b]| format!("Настройки щитов: {a}×{b} мм.")),
    );
    if sheets
        .iter()
        .flat_map(|f| &f.panels)
        .any(|p| p.source_size_mm.is_none())
    {
        notes.push("У ранее созданных щитов настройки не сохранены.".into());
    }
    for text in notes {
        out.labels.push(label([tab_x, y], text, Align::Start, None));
        y -= 6.;
    }
    if y <= reserve[3] + 4. || tab_x <= crate::MARGIN_LEFT + 50. {
        return Err("Ведомости опалубки не помещаются на листе; выберите меньше деталей".into());
    }
    let (left, right) = (crate::MARGIN_LEFT + 12., tab_x - 8.);
    let (mut x, mut top) = (left, size[1] - crate::MARGIN - 6.);
    let mut row_height: f64 = 0.;
    let mut face_no = BTreeMap::<ObjectId, usize>::new();
    // Only the lowest formed plane of a host receives that host's props.
    let mut plotted_props = BTreeSet::new();
    for face in &sheets {
        let is_support_plan = face.plan && plotted_props.insert(face.host);
        let plot = Plot::new(
            face,
            project
                .concrete
                .props
                .iter()
                .filter(|p| is_support_plan && p.host == face.host),
        );
        let [w, h] = plot.extent(scale);
        let width = (w + 27.).max(60.);
        let height = h + 40.;
        if x + width > right && x > left {
            top -= row_height;
            row_height = 0.;
            x = left;
        }
        if x + width > right || top - height < crate::MARGIN {
            return Err("Виды опалубки не помещаются на листе; выберите меньше деталей или уменьшите масштаб".into());
        }
        let name = if face.plan {
            format!("План низа {}", formwork::host_label(project, face.host))
        } else {
            let i = face_no.entry(face.host).or_default();
            *i += 1;
            format!(
                "Развёртка {} · {}",
                formwork::host_label(project, face.host),
                i
            )
        };
        draw_plot(
            &plot,
            &rows,
            out.views.len() as u32 + 1,
            name,
            [x, top - h - 17.],
            scale,
            &mut out,
        );
        x += width;
        row_height = row_height.max(height);
    }
    Ok(out)
}

pub fn formwork_drawing(
    project: &Project,
    id: ObjectId,
    mut objects: Vec<ObjectId>,
    number: &str,
) -> Result<Drawing, Error> {
    objects.sort_unstable();
    objects.dedup();
    if formwork::hosts(project, &objects).is_empty() {
        return Err("Для схемы раскладки сначала создайте щиты опалубки".into());
    }
    let mut d = Drawing {
        id,
        kind: DrawingKind::Formwork { objects },
        number: number.into(),
        title: TITLE.into(),
        sheet: SheetSize::A1,
        scale: 25.,
        views: Vec::new(),
        dimensions: Vec::new(),
        texts: Vec::new(),
        objects: Vec::new(),
        fingerprints: BTreeMap::new(),
        generated_revision: 0,
        issued_revision: None,
        multiple: 1,
        portrait: false,
    };
    let DrawingKind::Formwork { objects } = &d.kind else {
        unreachable!()
    };
    for size in [SheetSize::A1, SheetSize::A0] {
        d.sheet = size;
        let reserved = crate::title_block_area(project, &d)?;
        for scale in STANDARD_SCALES.into_iter().filter(|s| *s >= 20.) {
            d.scale = scale;
            if content(project, &d, objects, reserved).is_ok() {
                return Ok(crate::updated(project, &d));
            }
        }
    }
    Err("Схема опалубки не помещается на А0; выберите меньше деталей".into())
}

//! In-repo verification of every reference table in `data/reference`
//! (issue #103): parsing, units, the mass identity, the geometric area of the
//! section contour with root and toe radii (Green's formula), the section
//! identities W = I / y_max, i = √(I/A), Ix0 + Iy0 = 2·Ix, source keys and the
//! coverage lists in `data/reference/coverage`.
//!
//! A check may fail on a row only when the row's `notes` names the checked
//! value (documented exception); tolerances are listed in `sources.md`
//! («Сверка 1.0»).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::PathBuf;

/// Density of steel in the standards, kg/m per cm².
const RHO: f64 = 0.785;
/// Mass identity tolerance (sources.md).
const MASS_TOL: f64 = 0.02;
/// Contour area tolerances (sources.md).
const AREA_TOL: f64 = 0.01;
const TUBE_AREA_TOL: f64 = 0.005;
/// Identity tolerance, relative; values printed with few digits also get half
/// a unit of their last digit.
const IDENTITY_TOL: f64 = 0.01;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/reference")
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------- parsing

/// A CSV table; cells may be quoted ("a, b" and "" inside quotes).
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn split_line(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', false) if cell.is_empty() => quoted = true,
            ('"', true) if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            (',', false) => out.push(std::mem::take(&mut cell)),
            ('"', false) => return Err(format!("stray quote in {line:?}")),
            _ => cell.push(c),
        }
    }
    if quoted {
        return Err(format!("unterminated quote in {line:?}"));
    }
    out.push(cell);
    Ok(out)
}

fn parse(text: &str) -> Result<Table, String> {
    let mut lines = text.lines().enumerate();
    let (_, head) = lines.next().ok_or("empty file")?;
    let header = split_line(head)?;
    let unique: BTreeSet<_> = header.iter().collect();
    if unique.len() != header.len() {
        return Err("duplicate column".into());
    }
    let mut rows = Vec::new();
    for (n, line) in lines {
        if line.trim().is_empty() {
            return Err(format!("line {}: empty line", n + 1));
        }
        let cells = split_line(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        if cells.len() != header.len() {
            return Err(format!(
                "line {}: {} cells, header has {}",
                n + 1,
                cells.len(),
                header.len()
            ));
        }
        rows.push(cells);
    }
    Ok(Table { header, rows })
}

/// One row with access by column name.
struct Row<'a> {
    t: &'a Table,
    cells: &'a [String],
}

impl Row<'_> {
    fn get(&self, col: &str) -> Option<&str> {
        let i = self.t.header.iter().position(|h| h == col)?;
        Some(self.cells[i].as_str())
    }
    fn text(&self, col: &str) -> &str {
        self.get(col).unwrap_or("")
    }
    /// A numeric cell, `None` when the column is missing or the cell empty.
    fn num(&self, col: &str) -> Option<f64> {
        self.get(col)
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().unwrap())
    }
    /// Decimal places printed in a cell.
    fn decimals(&self, col: &str) -> i32 {
        self.text(col)
            .split('.')
            .nth(1)
            .map_or(0, |d| d.len() as i32)
    }
    fn notes(&self) -> String {
        self.text("notes").to_lowercase()
    }
}

/// Columns holding text, everything else must be a number (or empty).
const TEXT_COLUMNS: &[&str] = &[
    "designation",
    "series",
    "shape",
    "source",
    "notes",
    "on_request",
    "not_recommended",
    "pattern",
    "grade",
    "standard",
    "sp16_table",
    "product",
    "thickness_from_inclusive",
    "class",
    "name",
    "description",
    "unit",
    "profile_number",
];

/// The key a coverage list uses for a row.
fn key(file: &str, r: &Row) -> String {
    match file {
        "steel_grades" => format!(
            "{} {} {}{}..{}",
            r.text("grade"),
            r.text("sp16_table"),
            r.text("thickness_from_mm"),
            if r.text("thickness_from_inclusive") == "no" {
                "<"
            } else {
                ""
            },
            r.text("thickness_to_mm")
        ),
        "plates_gost_19903_2015" => r.text("t").to_string(),
        "checker_plates_gost_8568_77" => format!("{} {}", r.text("pattern"), r.text("t")),
        "concrete_classes" | "bolts_classes" => r.text("class").to_string(),
        "materials_constants" => r.text("name").to_string(),
        "bolts_geometry" => r.text("designation").to_string(),
        _ => r.text("designation").to_string(),
    }
}

// ------------------------------------------------- contour area (Green)

/// Area of a closed contour given as a counter-clockwise polygon whose
/// corners are rounded with the given radii (0 = sharp): straight segments
/// between tangent points and circular arcs, integrated with Green's formula
/// A = ½ ∮ (x dy − y dx). Concave corners (fillets) add material, convex
/// ones (toe and bend radii) remove it.
fn contour_area(corners: &[(f64, f64, f64)]) -> f64 {
    let n = corners.len();
    let mut ends = Vec::with_capacity(n); // (arc start, arc end, centre, sweep, r)
    for i in 0..n {
        let (px, py, _) = corners[(i + n - 1) % n];
        let (x, y, r) = corners[i];
        let (nx, ny, _) = corners[(i + 1) % n];
        let (l1, l2) = ((x - px).hypot(y - py), (nx - x).hypot(ny - y));
        let d1 = ((x - px) / l1, (y - py) / l1);
        let d2 = ((nx - x) / l2, (ny - y) / l2);
        let phi = (d1.0 * d2.1 - d1.1 * d2.0).atan2(d1.0 * d2.0 + d1.1 * d2.1);
        if r == 0.0 || phi.abs() < 1e-12 {
            ends.push(((x, y), (x, y), (x, y), 0.0, 0.0));
            continue;
        }
        let l = r * (phi.abs() / 2.0).tan();
        let a = (x - d1.0 * l, y - d1.1 * l);
        let b = (x + d2.0 * l, y + d2.1 * l);
        // Centre on the inner side of the turn.
        let s = phi.signum();
        let c = (a.0 - s * d1.1 * r, a.1 + s * d1.0 * r);
        ends.push((a, b, c, phi, r));
    }
    let mut twice = 0.0;
    for i in 0..n {
        let (a, b, c, phi, r) = ends[i];
        // Arc: ∮ x dy − y dx = r²·φ + (cx·Δy − cy·Δx).
        twice += r * r * phi + (c.0 * (b.1 - a.1) - c.1 * (b.0 - a.0));
        // Segment to the next corner's arc start.
        let next = ends[(i + 1) % n].0;
        twice += b.0 * next.1 - next.0 * b.1;
    }
    twice / 2.0
}

fn rect(w: f64, h: f64, r: f64) -> Vec<(f64, f64, f64)> {
    vec![(0.0, 0.0, r), (w, 0.0, r), (w, h, r), (0.0, h, r)]
}

/// I-section, flanges of thickness `tt` at the tip and `tr` at the web.
fn i_contour(h: f64, b: f64, s: f64, tt: f64, tr: f64, r: f64, toe: f64) -> Vec<(f64, f64, f64)> {
    let (x, y, w) = (b / 2.0, h / 2.0, s / 2.0);
    vec![
        (-x, -y, 0.0),
        (x, -y, 0.0),
        (x, -y + tt, toe),
        (w, -y + tr, r),
        (w, y - tr, r),
        (x, y - tt, toe),
        (x, y, 0.0),
        (-x, y, 0.0),
        (-x, y - tt, toe),
        (-w, y - tr, r),
        (-w, -y + tr, r),
        (-x, -y + tt, toe),
    ]
}

/// Channel, web at x = 0 … s, flanges to x = b.
#[allow(clippy::too_many_arguments)]
fn channel_contour(
    h: f64,
    b: f64,
    s: f64,
    tt: f64,
    tr: f64,
    r: f64,
    toe: f64,
    heel: f64,
) -> Vec<(f64, f64, f64)> {
    let y = h / 2.0;
    vec![
        (0.0, -y, heel),
        (b, -y, 0.0),
        (b, -y + tt, toe),
        (s, -y + tr, r),
        (s, y - tr, r),
        (b, y - tt, toe),
        (b, y, 0.0),
        (0.0, y, heel),
    ]
}

/// Angle with legs `a` (along x) and `b` (along y).
fn angle_contour(a: f64, b: f64, t: f64, r: f64, toe: f64, heel: f64) -> Vec<(f64, f64, f64)> {
    vec![
        (0.0, 0.0, heel),
        (a, 0.0, 0.0),
        (a, t, toe),
        (t, t, r),
        (t, b, toe),
        (0.0, b, 0.0),
    ]
}

/// Geometric area of a row in mm², `None` for tables without a contour.
fn geometric_area(file: &str, r: &Row) -> Option<f64> {
    let g = |c: &str| r.num(c).unwrap_or(0.0);
    Some(match file {
        "i_beams_gost_26020_83" | "i_beams_gost_r_57837_2017" | "i_beams_sto_ascm_20_93" => {
            contour_area(&i_contour(
                g("h"),
                g("b"),
                g("tw"),
                g("tf"),
                g("tf"),
                g("r"),
                0.0,
            ))
        }
        "i_beams_gost_8239_89" => {
            // Mean flange thickness at (b − s)/4 from the tip.
            let d = g("flange_slope_pct") / 100.0 * (g("b") - g("tw")) / 4.0;
            let (tf, tw) = (g("tf"), g("tw"));
            contour_area(&i_contour(
                g("h"),
                g("b"),
                tw,
                tf - d,
                tf + d,
                g("r"),
                g("r2"),
            ))
        }
        "channels_gost_8240_97" => {
            // Series У: slope 10 %, mean thickness at (b − s)/2 from the tip.
            let slope = if r.text("series") == "У" { 0.10 } else { 0.0 };
            let d = slope * (g("b") - g("tw")) / 2.0;
            let tf = g("tf");
            contour_area(&channel_contour(
                g("h"),
                g("b"),
                g("tw"),
                tf - d,
                tf + d,
                g("r"),
                g("r2"),
                0.0,
            ))
        }
        "angles_equal_gost_8509_93" => {
            contour_area(&angle_contour(g("b"), g("b"), g("t"), g("r"), g("r2"), 0.0))
        }
        "angles_unequal_gost_8510_86" => {
            contour_area(&angle_contour(g("B"), g("b"), g("t"), g("r"), g("r2"), 0.0))
        }
        "angles_bent_gost_19771_93" => {
            let (t, ri) = (g("t"), g("r"));
            contour_area(&angle_contour(g("b"), g("b"), t, ri, 0.0, ri + t))
        }
        "channels_bent_gost_8278_83" => {
            let (t, ri) = (g("t"), g("r"));
            contour_area(&channel_contour(g("h"), g("b"), t, t, t, ri, 0.0, ri + t))
        }
        "hollow_sections_gost_30245_2003" => {
            let (h, b, t, ro) = (g("h"), g("b"), g("t"), g("r_outer"));
            contour_area(&rect(b, h, ro)) - contour_area(&rect(b - 2.0 * t, h - 2.0 * t, ro - t))
        }
        _ => return None,
    })
}

// ------------------------------------------------------------- checks

/// A failed check: (row key, value names the notes must mention, message).
type Failure = (String, &'static [&'static str], String);

fn close(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= (rel * b.abs()).max(abs)
}

/// Every check of one table; returns failures not documented in `notes`.
fn check(file: &str, text: &str, sources: &BTreeSet<String>) -> Vec<String> {
    let table = match parse(text) {
        Ok(t) => t,
        Err(e) => return vec![format!("{file}: {e}")],
    };
    let mut fails: Vec<(usize, Failure)> = Vec::new();
    let mut out = Vec::new();
    for col in ["source", "notes"] {
        if !table.header.iter().any(|h| h == col) {
            out.push(format!("{file}: no column {col}"));
        }
    }
    let mut keys = BTreeSet::new();
    for (i, cells) in table.rows.iter().enumerate() {
        let r = Row { t: &table, cells };
        let k = key(file, &r);
        if k.is_empty() || !keys.insert(k.clone()) {
            out.push(format!(
                "{file}: row {}: empty or repeated key {k:?}",
                i + 2
            ));
        }
        // Units: every non-text column is a finite, non-negative number.
        for (h, c) in table.header.iter().zip(cells) {
            if TEXT_COLUMNS.contains(&h.as_str()) || c.is_empty() {
                continue;
            }
            // Alternatives are written "19|22".
            for part in c.split('|') {
                match part.parse::<f64>() {
                    Ok(v) if v.is_finite() && v >= 0.0 => {}
                    _ => out.push(format!("{file}: {k}: {h} = {c:?} is not a number")),
                }
            }
        }
        for s in r.text("source").split(';') {
            if !sources.contains(s.trim()) {
                out.push(format!("{file}: {k}: source key {s:?} not in sources.md"));
            }
        }
        if out.iter().any(|o| o.contains("is not a number")) {
            continue;
        }
        row_checks(file, &r, &k, &mut |f| fails.push((i, f)));
    }
    for (i, (k, names, msg)) in fails {
        let notes = Row {
            t: &table,
            cells: &table.rows[i],
        }
        .notes();
        if !names.iter().any(|n| notes.contains(&n.to_lowercase())) {
            out.push(format!("{file}: {k}: {msg}"));
        }
    }
    if file == "steel_grades" {
        steel_ranges(&table, &mut out);
    }
    out
}

const MASS: &[&str] = &["масс", "mass"];
const AREA: &[&str] = &["площад", "area", "геометр"];

fn row_checks(file: &str, r: &Row, k: &str, fail: &mut dyn FnMut(Failure)) {
    let k = k.to_string();
    let half = |c: &str| 0.6 * 10f64.powi(-r.decimals(c));
    // Mass identity.
    if let (Some(a), Some(m)) = (r.num("area_cm2"), r.num("mass_kg_m"))
        && !close(m, a * RHO, MASS_TOL, 0.0)
    {
        fail((
            k.clone(),
            MASS,
            format!("mass {m} vs 0.785·A = {:.3}", a * RHO),
        ));
    }
    // Contour area.
    if let (Some(a), Some(geo)) = (r.num("area_cm2"), geometric_area(file, r)) {
        let tol = if file.starts_with("hollow") {
            TUBE_AREA_TOL
        } else {
            AREA_TOL
        };
        if !close(geo / 100.0, a, tol, 0.0) {
            fail((
                k.clone(),
                AREA,
                format!("area {a} vs contour {:.3} cm²", geo / 100.0),
            ));
        }
    }
    // Pipes: area and mass of the ring.
    if let (Some(d), Some(t)) = (r.num("D"), r.num("t")) {
        let ring = PI * t * (d - t) / 100.0;
        if let Some(a) = r.num("area_cm2_calc")
            && !close(a, ring, 0.005, half("area_cm2_calc"))
        {
            fail((
                k.clone(),
                AREA,
                format!("area {a} vs π·t·(D − t) = {ring:.3}"),
            ));
        }
        if let Some(m) = r.num("mass_kg_m") {
            let formula = 0.0246615 * t * (d - t);
            if !close(m, formula, 0.01, 0.011) {
                fail((
                    k.clone(),
                    MASS,
                    format!("mass {m} vs 0.0246615·t·(D − t) = {formula:.3}"),
                ));
            }
        }
    }
    // Flats and plates: the standards' own mass formulas.
    if file.starts_with("flats") {
        let (t, b) = (r.num("t").unwrap_or(0.0), r.num("b").unwrap_or(0.0));
        if !close(r.num("area_cm2").unwrap_or(0.0), t * b / 100.0, 1e-9, 1e-9) {
            fail((k.clone(), AREA, "area ≠ a·b".into()));
        }
        let m = r.num("mass_kg_m").unwrap_or(0.0);
        if !close(m, 0.00785 * t * b, 0.0, 0.0006) {
            fail((k.clone(), MASS, format!("mass {m} vs 0.00785·a·b")));
        }
    }
    if file.starts_with("plates") {
        let (t, m) = (
            r.num("t").unwrap_or(0.0),
            r.num("mass_kg_m2").unwrap_or(0.0),
        );
        if !close(m, 7.85 * t, 0.0, 0.006) {
            fail((k.clone(), MASS, format!("mass {m} vs 7.85·t")));
        }
    }
    if file.starts_with("checker") {
        let (t, m) = (
            r.num("t").unwrap_or(0.0),
            r.num("mass_kg_m2").unwrap_or(0.0),
        );
        if m <= 7.85 * t {
            fail((k.clone(), MASS, "ribs must add mass over 7.85·t".into()));
        }
    }
    // i = √(I/A).
    for (i, big) in [
        ("ix_cm", "Ix_cm4"),
        ("iy_cm", "Iy_cm4"),
        ("iu_cm", "Iu_cm4"),
        ("ix0_cm", "Ix0_cm4"),
        ("iy0_cm", "Iy0_cm4"),
    ] {
        if let (Some(iv), Some(iv_big), Some(a)) = (r.num(i), r.num(big), r.num("area_cm2")) {
            let want = (iv_big / a).sqrt();
            if !close(iv, want, IDENTITY_TOL, half(i)) {
                fail((
                    k.clone(),
                    names(i, big),
                    format!("{i} {iv} vs √({big}/A) = {want:.3}"),
                ));
            }
        }
    }
    // W = I / y_max.
    let g = |c: &str| r.num(c);
    let mut w = |wc: &'static str, ic: &'static str, y_mm: Option<f64>| {
        if let (Some(wv), Some(iv), Some(y)) = (g(wc), g(ic), y_mm) {
            let want = iv / (y / 10.0);
            if !close(wv, want, IDENTITY_TOL, half(wc)) {
                fail((
                    k.clone(),
                    names(wc, ic),
                    format!("{wc} {wv} vs {ic}/y = {want:.3}"),
                ));
            }
        }
    };
    let h = g("h");
    let b = g("b");
    match file {
        f if f.starts_with("i_beams") || f.starts_with("hollow") => {
            w("Wx_cm3", "Ix_cm4", h.map(|v| v / 2.0));
            w("Wy_cm3", "Iy_cm4", b.map(|v| v / 2.0));
        }
        "channels_gost_8240_97" => {
            w("Wx_cm3", "Ix_cm4", h.map(|v| v / 2.0));
            w(
                "Wy_cm3",
                "Iy_cm4",
                b.zip(g("z0_cm")).map(|(b, z)| b - 10.0 * z),
            );
        }
        "channels_bent_gost_8278_83" => {
            w("Wx_cm3", "Ix_cm4", h.map(|v| v / 2.0));
            w(
                "Wy_cm3",
                "Iy_cm4",
                b.zip(g("x0_cm")).map(|(b, x)| b - 10.0 * x),
            );
        }
        "angles_equal_gost_8509_93" => {
            w(
                "Wx_cm3",
                "Ix_cm4",
                b.zip(g("z0_cm")).map(|(b, z)| b - 10.0 * z),
            );
        }
        "angles_unequal_gost_8510_86" => {
            w(
                "Wx_cm3",
                "Ix_cm4",
                g("B").zip(g("y0_cm")).map(|(bb, y)| bb - 10.0 * y),
            );
            w(
                "Wy_cm3",
                "Iy_cm4",
                b.zip(g("x0_cm")).map(|(b, x)| b - 10.0 * x),
            );
        }
        _ => {}
    }
    // Equal angles: Ix0 + Iy0 = 2·Ix.
    if (file.contains("angles_equal") || file.contains("angles_bent"))
        && let (Some(x0), Some(y0), Some(x)) = (g("Ix0_cm4"), g("Iy0_cm4"), g("Ix_cm4"))
        && !close(x0 + y0, 2.0 * x, IDENTITY_TOL, half("Ix_cm4") * 2.0)
    {
        fail((
            k.clone(),
            &["ix0", "iy0", "ix "],
            format!("Ix0 + Iy0 = {:.2} vs 2·Ix = {:.2}", x0 + y0, 2.0 * x),
        ));
    }
}

/// The value names a note may use for a failed identity.
fn names(a: &str, b: &str) -> &'static [&'static str] {
    let base = |c: &str| c.split('_').next().unwrap().to_lowercase();
    // Leaked once per distinct pair; the set is small and fixed.
    let v: Vec<&'static str> = vec![
        Box::leak(base(a).into_boxed_str()),
        Box::leak(base(b).into_boxed_str()),
    ];
    Box::leak(v.into_boxed_slice())
}

/// Thickness ranges of a grade in one table are contiguous and the
/// resistances are consistent: Ry ≤ Ryn < Run, Ru ≤ Run.
fn steel_ranges(t: &Table, out: &mut Vec<String>) {
    let mut last: BTreeMap<(String, String), Option<f64>> = BTreeMap::new();
    for cells in &t.rows {
        let r = Row { t, cells };
        let k = key("steel_grades", &r);
        let id = (
            r.text("grade").to_string(),
            r.text("sp16_table").to_string(),
        );
        let from = r.num("thickness_from_mm");
        match (last.get(&id), from) {
            (None, _) => {}
            (Some(Some(prev)), Some(f)) => {
                let inclusive = r.text("thickness_from_inclusive") == "yes";
                if f < *prev || (f == *prev && inclusive) || (f > *prev && !inclusive) {
                    out.push(format!("steel_grades: {k}: range does not continue {prev}"));
                }
            }
            _ => out.push(format!("steel_grades: {k}: open range in the middle")),
        }
        last.insert(id, r.num("thickness_to_mm"));
        let v = |c| r.num(c).unwrap_or(0.0);
        if !(v("Ry_MPa") <= v("Ryn_MPa")
            && v("Ryn_MPa") < v("Run_MPa")
            && v("Ru_MPa") <= v("Run_MPa"))
        {
            out.push(format!("steel_grades: {k}: resistances out of order"));
        }
    }
}

// ----------------------------------------------------------- sources.md

/// Source keys: first column of the key table and the bold names of the
/// second sources in `sources.md`.
fn source_keys(md: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for line in md.lines() {
        if let Some(rest) = line.strip_prefix("| ") {
            let cell = rest.split(" |").next().unwrap_or("").trim();
            if !cell.is_empty()
                && cell
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            {
                keys.insert(cell.to_string());
            }
        }
        if let Some(rest) = line.strip_prefix("- **")
            && let Some(name) = rest.split("**").next()
        {
            keys.insert(name.to_string());
        }
    }
    keys
}

fn csv_files() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().into_string().unwrap();
            n.strip_suffix(".csv").map(str::to_string)
        })
        .collect();
    v.sort();
    v
}

// ------------------------------------------------------------- coverage

/// Coverage list: `designation`, `designation | исключено: …` (in the
/// standard, not in the CSV) or `+designation | не подтверждено: …` (in the
/// CSV, not found in the primary source).
struct Coverage {
    listed: BTreeSet<String>,
    excluded: BTreeSet<String>,
    unconfirmed: BTreeSet<String>,
}

fn parse_coverage(text: &str) -> Result<Coverage, String> {
    if !text
        .lines()
        .any(|l| l.starts_with('#') && l.contains("http"))
    {
        return Err("no source URL in the header".into());
    }
    let mut c = Coverage {
        listed: BTreeSet::new(),
        excluded: BTreeSet::new(),
        unconfirmed: BTreeSet::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let (name, reason) = match line.split_once(" | ") {
            Some((n, r)) => (n.trim(), Some(r.trim())),
            None => (line.trim(), None),
        };
        let (set, name) = match (name.strip_prefix('+'), reason) {
            (Some(n), Some(r)) if r.starts_with("не подтверждено:") && r.len() > 30 => {
                (&mut c.unconfirmed, n)
            }
            (None, Some(r)) if r.starts_with("исключено:") && r.len() > 25 => {
                (&mut c.excluded, name)
            }
            (None, None) => (&mut c.listed, name),
            _ => return Err(format!("bad line {line:?}")),
        };
        if !set.insert(name.to_string()) {
            return Err(format!("{name} listed twice"));
        }
    }
    Ok(c)
}

fn check_coverage(file: &str, csv: &str, list: &str) -> Vec<String> {
    let c = match parse_coverage(list) {
        Ok(c) => c,
        Err(e) => return vec![format!("coverage/{file}.txt: {e}")],
    };
    let t = parse(csv).unwrap();
    let ours: BTreeSet<String> = t
        .rows
        .iter()
        .map(|cells| key(file, &Row { t: &t, cells }))
        .collect();
    let mut out = Vec::new();
    let expected: BTreeSet<String> = c.listed.union(&c.unconfirmed).cloned().collect();
    for k in ours.difference(&expected) {
        out.push(format!(
            "{file}: {k} is in the CSV but not in the coverage list"
        ));
    }
    for k in expected.difference(&ours) {
        out.push(format!(
            "{file}: {k} is in the coverage list but not in the CSV"
        ));
    }
    for k in c.excluded.intersection(&ours) {
        out.push(format!("{file}: {k} is excluded but present in the CSV"));
    }
    out
}

/// Tables of the standards in issue #103: each has a coverage list and a row
/// in «Сверка 1.0».
const STANDARD_TABLES: &[&str] = &[
    "angles_bent_gost_19771_93",
    "angles_equal_gost_8509_93",
    "angles_unequal_gost_8510_86",
    "channels_bent_gost_8278_83",
    "channels_gost_8240_97",
    "checker_plates_gost_8568_77",
    "flats_gost_103_2006",
    "hollow_sections_gost_30245_2003",
    "i_beams_gost_26020_83",
    "i_beams_gost_8239_89",
    "i_beams_gost_r_57837_2017",
    "i_beams_sto_ascm_20_93",
    "pipes_round_gost_10704_91",
    "pipes_water_gas_gost_3262_75",
    "plates_gost_19903_2015",
    "steel_grades",
];

// ---------------------------------------------------------------- tests

#[test]
fn every_row_of_every_reference_table_passes_its_checks() {
    let md = read(dir().join("sources.md"));
    let sources = source_keys(&md);
    let files = csv_files();
    assert!(files.len() >= 20, "{files:?}");
    let mut out = Vec::new();
    let mut rows = 0;
    for f in &files {
        let text = read(dir().join(format!("{f}.csv")));
        rows += text.lines().count() - 1;
        out.extend(check(f, &text, &sources));
    }
    assert!(
        out.is_empty(),
        "{} failures:\n{}",
        out.len(),
        out.join("\n")
    );
    assert!(rows > 3000, "{rows}");
    // No silent skips: the contour check ran on every rolled and bent section.
    let mut contours = 0;
    for f in &files {
        let t = parse(&read(dir().join(format!("{f}.csv")))).unwrap();
        for cells in &t.rows {
            let r = Row { t: &t, cells };
            if r.num("area_cm2").is_some() && geometric_area(f, &r).is_some() {
                contours += 1;
            }
        }
    }
    // 81 + 17 + 340 + 76 I-beams, 36 channels, 89 + 62 angles, 577 tubes,
    // 173 bent channels, 19 bent angles.
    assert_eq!(contours, 1470);
}

#[test]
fn every_standard_has_a_coverage_list_and_a_comparison_record() {
    let md = read(dir().join("sources.md"));
    let record = md
        .split("## Сверка 1.0")
        .nth(1)
        .expect("«Сверка 1.0» in sources.md");
    let mut out = Vec::new();
    for f in STANDARD_TABLES {
        let csv = read(dir().join(format!("{f}.csv")));
        let list = read(dir().join("coverage").join(format!("{f}.txt")));
        out.extend(check_coverage(f, &csv, &list));
        if !record.contains(&format!("`{f}.csv`")) {
            out.push(format!("{f}: no row in «Сверка 1.0»"));
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

#[test]
fn the_checker_catches_corrupted_values() {
    let md = read(dir().join("sources.md"));
    let sources = source_keys(&md);
    let file = "i_beams_gost_r_57837_2017";
    let text = read(dir().join(format!("{file}.csv")));
    assert!(check(file, &text, &sources).is_empty());
    let row = text.lines().find(|l| l.starts_with("20Б1,")).unwrap();
    let corrupt = |from: &str, to: &str| text.replacen(row, &row.replacen(from, to, 1), 1);
    // 20Б1: A = 27,16 cm²; a wrong area breaks the mass and contour checks.
    let bad = check(file, &corrupt(",27.16,", ",29.16,"), &sources);
    assert!(
        bad.iter().any(|e| e.contains("20Б1") && e.contains("mass")),
        "{bad:?}"
    );
    assert!(
        bad.iter()
            .any(|e| e.contains("20Б1") && e.contains("contour")),
        "{bad:?}"
    );
    // A flange of 9 mm instead of 8 breaks the contour area only.
    let bad = check(file, &corrupt(",5.5,8,", ",5.5,9,"), &sources);
    assert!(
        bad.iter()
            .any(|e| e.contains("20Б1") && e.contains("contour")),
        "{bad:?}"
    );
    // A wrong moment of inertia breaks W = I/y and i = √(I/A).
    let ix = row.split(',').nth(9).unwrap();
    let bad = check(file, &corrupt(&format!(",{ix},"), ",2000,"), &sources);
    assert!(bad.iter().any(|e| e.contains("Wx_cm3")), "{bad:?}");
    assert!(bad.iter().any(|e| e.contains("ix_cm")), "{bad:?}");
    // Unknown source, a broken row and a non-number.
    assert!(!check(file, &corrupt("GOSTR57837", "NOWHERE"), &sources).is_empty());
    assert!(!check(file, &text.replacen(row, "20Б1,Б,200", 1), &sources).is_empty());
    assert!(!check(file, &corrupt(",27.16,", ",27,16,"), &sources).is_empty());
    assert!(!check(file, &corrupt(",27.16,", ",abc,"), &sources).is_empty());
    // A documented exception: the same corruption passes when notes name it.
    let documented = text.replacen(
        row,
        &format!(
            "{}площадь и масса — проверка",
            row.replacen(",27.16,", ",29.16,", 1)
        ),
        1,
    );
    let left = check(file, &documented, &sources);
    assert!(
        left.iter()
            .all(|e| !e.contains("mass") && !e.contains("contour")),
        "{left:?}"
    );
}

#[test]
fn coverage_lists_catch_missing_and_extra_designations() {
    let csv = "designation,source,notes\nA,X,\nB,X,\n";
    let head = "# источник: https://example.org\n";
    assert!(check_coverage("t", csv, &format!("{head}A\nB\n")).is_empty());
    assert!(!check_coverage("t", csv, &format!("{head}A\n")).is_empty());
    assert!(!check_coverage("t", csv, &format!("{head}A\nB\nC\n")).is_empty());
    let excluded = format!("{head}A\nB\nC | исключено: серия не входит в каталог 1.0\n");
    assert!(check_coverage("t", csv, &excluded).is_empty());
    let unconfirmed = format!("{head}A\n+B | не подтверждено: нет в доступном издании стандарта\n");
    assert!(check_coverage("t", csv, &unconfirmed).is_empty());
    assert!(!check_coverage("t", csv, &format!("{head}A\nB | исключено:\n")).is_empty());
    assert!(!check_coverage("t", csv, "A\nB\n").is_empty());
}

#[test]
fn green_contour_area_matches_closed_forms() {
    // Rounded rectangle: w·h − (4 − π)·r².
    let a = contour_area(&rect(100.0, 50.0, 10.0));
    assert!((a - (5000.0 - (4.0 - PI) * 100.0)).abs() < 1e-9, "{a}");
    // I-section with four root fillets.
    let (h, b, s, t, r) = (200.0, 100.0, 5.5, 8.0, 11.0);
    let closed = 2.0 * b * t + (h - 2.0 * t) * s + (4.0 - PI) * r * r;
    let a = contour_area(&i_contour(h, b, s, t, t, r, 0.0));
    assert!((a - closed).abs() < 1e-9, "{a} vs {closed}");
    // Angle: t·(2b − t) + (1 − π/4)·(R² − 2r²).
    let (b, t, rr, r) = (75.0, 6.0, 9.0, 3.0);
    let closed = t * (2.0 * b - t) + (1.0 - PI / 4.0) * (rr * rr - 2.0 * r * r);
    let a = contour_area(&angle_contour(b, b, t, rr, r, 0.0));
    assert!((a - closed).abs() < 1e-9, "{a} vs {closed}");
}

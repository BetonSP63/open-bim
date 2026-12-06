//! Linked geometry is reconstructed from STEP, never imported as editable parts.
use super::{
    ImportReport, Reader, Shape, Transform, V3, cross, dot, length_scale, regular_polygon, unit,
};
use crate::step::{self, Entity, File, Value};
use open_bim_geometry::{Body, Point3};
use open_bim_model::{Project, ReferenceCrs, ReferenceModel, ReferencePlacement};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_TRIANGLES: usize = 2_000_000;
pub const ALIGNMENT_PROMPT_MM: f64 = 1_000_000.;

#[derive(Clone, Debug, Default)]
pub struct ReferenceMesh {
    pub positions: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
}

impl ReferenceMesh {
    fn append(&mut self, other: Self) -> Result<(), String> {
        if self.triangles.len() + other.triangles.len() > MAX_TRIANGLES
            || self.positions.len() + other.positions.len() > MAX_TRIANGLES * 3
        {
            return Err("Слишком большая сетка опорного IFC".into());
        }
        let offset = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.triangles
            .extend(other.triangles.into_iter().map(|t| t.map(|i| i + offset)));
        Ok(())
    }

    fn transform(&mut self, f: impl Fn(V3) -> V3) {
        for p in &mut self.positions {
            *p = f(*p);
        }
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(self.positions.len().to_le_bytes());
        for v in self.positions.iter().flatten() {
            hash.update(v.to_le_bytes());
        }
        for i in self.triangles.iter().flatten() {
            hash.update(i.to_le_bytes());
        }
        hash.finalize().into()
    }
}

#[derive(Clone, Debug)]
pub struct ReferenceObject {
    pub class: String,
    pub name: String,
    pub storey: Option<String>,
    pub properties: BTreeMap<String, String>,
    pub mesh: ReferenceMesh,
    pub geometry_hash: [u8; 32],
}

#[derive(Clone, Debug)]
pub struct ReferenceScene {
    pub sha256: String,
    /// Map/site origin before manual translation, in project millimetres.
    pub shared_origin_mm: V3,
    pub objects: BTreeMap<String, ReferenceObject>,
    pub report: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferenceDiff {
    pub added: BTreeSet<String>,
    pub removed: BTreeSet<String>,
    pub changed: BTreeSet<String>,
}

impl ReferenceScene {
    pub fn needs_alignment_choice(&self) -> bool {
        Point3(self.shared_origin_mm).distance(Point3([0.; 3])) > ALIGNMENT_PROMPT_MM
    }

    pub fn diff(&self, updated: &Self) -> ReferenceDiff {
        let mut difference = ReferenceDiff::default();
        for (guid, old) in &self.objects {
            match updated.objects.get(guid) {
                None => {
                    difference.removed.insert(guid.clone());
                }
                Some(new)
                    if old.geometry_hash != new.geometry_hash
                        || old.properties != new.properties
                        || old.name != new.name
                        || old.storey != new.storey
                        || old.class != new.class =>
                {
                    difference.changed.insert(guid.clone());
                }
                _ => {}
            }
        }
        difference.added.extend(
            updated
                .objects
                .keys()
                .filter(|k| !self.objects.contains_key(*k))
                .cloned(),
        );
        difference
    }
}

pub fn relative_path(path: &Path, project_path: &Path) -> PathBuf {
    let path = path
        .canonicalize()
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_owned());
    let parent = project_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let Ok(parent) = parent.canonicalize() else {
        return path;
    };
    let mut target = path.components().peekable();
    let mut base = parent.components().peekable();
    while target.peek().is_some() && target.peek() == base.peek() {
        target.next();
        base.next();
    }
    if base.peek().is_some_and(|p| {
        matches!(
            p,
            std::path::Component::Prefix(_) | std::path::Component::RootDir
        )
    }) {
        return path;
    }
    let mut relative = PathBuf::new();
    for _ in base {
        relative.push("..");
    }
    relative.extend(target.map(|c| c.as_os_str()));
    relative
}

pub fn reopen(
    project_path: &Path,
    project: &Project,
    link: &ReferenceModel,
) -> Result<ReferenceScene, String> {
    load(&link.resolve(project_path), project, link.placement)
}

pub fn load(
    path: &Path,
    project: &Project,
    placement: ReferencePlacement,
) -> Result<ReferenceScene, String> {
    decode(&read_file(path)?, project, placement)
}

pub fn load_file_crs(path: &Path) -> Result<Option<ReferenceCrs>, String> {
    file_crs(&read_file(path)?)
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let read = || -> std::io::Result<Vec<u8>> {
        let metadata = std::fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(std::io::Error::other("ожидался обычный файл IFC"));
        }
        let file = std::fs::File::open(path)?;
        if metadata.len() > step::MAX_FILE_BYTES as u64 {
            return Err(std::io::Error::other("превышен размер файла IFC"));
        }
        let mut bytes = Vec::new();
        file.take(step::MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    read().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("Файл опорной модели не найден: {}", path.display())
        } else {
            format!(
                "Не удалось прочитать опорную модель {}: {error}",
                path.display()
            )
        }
    })
}

fn refs(v: &Value) -> impl Iterator<Item = u64> + '_ {
    v.as_list().unwrap_or(&[]).iter().filter_map(Value::as_ref)
}

fn suffix<T>(result: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    result.map_err(|e| e.to_string())
}

fn attribute(v: &Value) -> Option<String> {
    match v {
        Value::List(l) => Some(
            l.iter()
                .filter_map(attribute)
                .collect::<Vec<_>>()
                .join("; "),
        ),
        Value::Typed(_, v) => attribute(v),
        Value::Enum(v) | Value::String(v) => Some(v.clone()),
        Value::Integer(v) => Some(v.to_string()),
        Value::Real(v) => Some(v.to_string()),
        _ => None,
    }
}

fn flatten_properties(reader: &Reader<'_>, set: &Entity) -> BTreeMap<String, String> {
    fn walk(
        reader: &Reader<'_>,
        prefix: &str,
        id: u64,
        depth: usize,
        out: &mut BTreeMap<String, String>,
    ) {
        if depth > 12 || out.len() >= 10_000 {
            return;
        }
        let Ok(p) = reader.get(id) else { return };
        let Some(name) = reader.arg(p, 0).as_str() else {
            return;
        };
        let key = format!("{prefix}.{name}");
        if p.kind == "IFCCOMPLEXPROPERTY" {
            for id in refs(reader.arg(p, 3)) {
                walk(reader, &key, id, depth + 1, out);
            }
        } else if let Some(value) = attribute(reader.arg(p, 2)) {
            out.insert(key, value);
        }
    }
    let mut result = BTreeMap::new();
    let name = reader.arg(set, 2).as_str().unwrap_or("Pset");
    if set.kind == "IFCPROPERTYSET" {
        for id in refs(reader.arg(set, 4)) {
            walk(reader, name, id, 0, &mut result);
        }
    }
    result
}

fn map_crs(
    reader: &Reader<'_>,
    file: &File,
    context: Option<u64>,
) -> Result<Option<ReferenceCrs>, String> {
    let Some(map) = file.entities.values().find(|e| {
        e.kind == "IFCMAPCONVERSION"
            && context.is_none_or(|id| reader.arg(e, 0).as_ref() == Some(id))
    }) else {
        return Ok(None);
    };
    let crs = reader.reference(map, 1)?;
    if crs.kind != "IFCPROJECTEDCRS" {
        return Err("цель IfcMapConversion не IfcProjectedCRS".into());
    }
    let number = |i| reader.arg(map, i).as_f64().filter(|v| v.is_finite());
    let map_unit = match reader.arg(crs, 6).as_ref() {
        None => reader.scale,
        Some(id) => {
            let unit = reader.get(id)?;
            match (
                unit.kind.as_str(),
                reader.arg(unit, 3).as_enum(),
                reader.arg(unit, 2).as_enum(),
            ) {
                ("IFCSIUNIT", Some("METRE"), None) => 1000.,
                ("IFCSIUNIT", Some("METRE"), Some("MILLI")) => 1.,
                ("IFCSIUNIT", Some("METRE"), Some("CENTI")) => 10.,
                ("IFCSIUNIT", Some("METRE"), Some("DECI")) => 100.,
                ("IFCSIUNIT", Some("METRE"), Some("KILO")) => 1_000_000.,
                ("IFCCONVERSIONBASEDUNIT", _, _) => {
                    let conversion = reader.reference(unit, 3)?;
                    let magnitude = reader
                        .arg(conversion, 0)
                        .as_f64()
                        .ok_or("неверная единица карты")?;
                    let base = reader.reference(conversion, 1)?;
                    if reader.arg(base, 3).as_enum() != Some("METRE")
                        || reader.arg(base, 2).as_enum().is_some()
                    {
                        return Err("базовая единица карты не метр".into());
                    }
                    1000. * magnitude
                }
                _ => return Err("единица системы координат не поддерживается".into()),
            }
        }
    };
    let [x, y, _] = unit([number(5).unwrap_or(1.), number(6).unwrap_or(0.), 0.])
        .ok_or("нулевая ось IfcMapConversion")?;
    let result = ReferenceCrs {
        name: reader
            .arg(crs, 0)
            .as_str()
            .ok_or("не задано имя IfcProjectedCRS")?
            .into(),
        origin_mm: [
            number(2).ok_or("не задан Eastings")?,
            number(3).ok_or("не задан Northings")?,
            number(4).ok_or("не задан OrthogonalHeight")?,
        ]
        .map(|v| v * map_unit),
        x_axis: [x, y],
        scale: number(7).unwrap_or(1.) * map_unit / reader.scale,
    };
    suffix(result.validate())?;
    Ok(Some(result))
}

fn inverse(frame: Transform) -> Transform {
    let axes = std::array::from_fn(|i| std::array::from_fn(|j| frame.axes[j][i]));
    Transform {
        origin: frame.inverse_point([0.; 3]),
        axes,
    }
}

fn coordinates(reader: &Reader<'_>, v: &Value) -> Result<V3, String> {
    let list = v
        .as_list()
        .filter(|v| v.len() == 3)
        .ok_or("ожидалось три координаты")?;
    let mut p = [0.; 3];
    for (out, x) in p.iter_mut().zip(list) {
        *out = x
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or("неверная координата")?
            * reader.scale;
        if out.abs() > 1e12 {
            return Err("координата вне диапазона".into());
        }
    }
    Ok(p)
}

fn indices(v: &Value, size: usize) -> Result<Vec<u32>, String> {
    v.as_list()
        .ok_or("нет индексов граней")?
        .iter()
        .map(|i| {
            if let Value::Integer(i) = i
                && *i > 0
                && (*i as u64) <= size as u64
            {
                return Ok((*i - 1) as u32);
            }
            Err("индекс вершины вне диапазона".into())
        })
        .collect()
}

// The prism kernel already triangulates planar concave loops and holes.
// Project each face onto an orthonormal local plane, then take its top cap.
fn face(mesh: &mut ReferenceMesh, rings: &[Vec<u32>]) -> Result<(), String> {
    let ring = rings
        .first()
        .filter(|r| r.len() >= 3)
        .ok_or("пустая грань")?;
    if ring.len() == 3 && rings.len() == 1 {
        mesh.triangles.push([ring[0], ring[1], ring[2]]);
        return Ok(());
    }
    let origin = mesh.positions[ring[0] as usize];
    let delta = |i: u32| std::array::from_fn(|k| mesh.positions[i as usize][k] - origin[k]);
    let x = ring
        .iter()
        .skip(1)
        .find_map(|i| unit(delta(*i)))
        .ok_or("вырожденная грань")?;
    let normal = unit(ring.windows(2).fold([0.; 3], |a, p| {
        let n = cross(delta(p[0]), delta(p[1]));
        std::array::from_fn(|i| a[i] + n[i])
    }))
    .ok_or("вырожденная грань")?;
    let y = cross(normal, x);
    let mut loops = rings.iter().map(|r| {
        r.iter()
            .map(|i| {
                let d = delta(*i);
                [dot(d, x), dot(d, y)]
            })
            .collect::<Vec<_>>()
    });
    let outer = loops.next().unwrap();
    let holes: Vec<_> = loops.collect();
    let solid = suffix(Body::prism_with_voids(
        &outer,
        1.,
        &[],
        &holes,
        Point3([0.; 3]),
    ))?;
    let (vertices, triangles) = suffix(solid.tessellation_f64())?;
    let mut cap = ReferenceMesh::default();
    let mut remap = BTreeMap::new();
    for triangle in triangles {
        if triangle.iter().all(|i| vertices[*i as usize][2] > 0.5) {
            cap.triangles.push(triangle.map(|i| {
                *remap.entry(i).or_insert_with(|| {
                    let p = vertices[i as usize];
                    let idx = cap.positions.len() as u32;
                    cap.positions.push(std::array::from_fn(|k| {
                        origin[k] + p[0] * x[k] + p[1] * y[k]
                    }));
                    idx
                })
            }));
        }
    }
    mesh.append(cap)
}

fn extruded(reader: &Reader<'_>, item: &Entity) -> Result<ReferenceMesh, String> {
    let (profile, profile_frame, _) = reader.profile(reader.reference(item, 0)?)?;
    let position = reader
        .arg(item, 1)
        .as_ref()
        .map(|id| reader.placement3d(reader.get(id)?))
        .transpose()?
        .unwrap_or(Transform::IDENTITY);
    let direction = unit(reader.coordinates(reader.reference(item, 2)?, false)?)
        .ok_or("нулевое направление")?;
    let depth = reader.length(reader.arg(item, 3))?;
    let (outer, holes) = match profile {
        Shape::Contour(a, b) => (a, b),
        Shape::Circle(r) => (regular_polygon(r), Vec::new()),
        Shape::Profile(p) => suffix(p.outline())?,
    };
    let (positions, mut triangles) = suffix(
        suffix(Body::prism_with_voids(
            &outer,
            depth,
            &[],
            &holes,
            Point3([0.; 3]),
        ))?
        .tessellation_f64(),
    )?;
    if direction[2].abs() < 1e-12 {
        return Err("выдавливание в плоскости профиля".into());
    }
    if direction[2] < 0. {
        triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let positions = positions
        .into_iter()
        .map(|[x, y, z]| {
            let p = profile_frame.apply([x, y, 0.]);
            position.apply(std::array::from_fn(|i| p[i] + direction[i] * z))
        })
        .collect();
    Ok(ReferenceMesh {
        positions,
        triangles,
    })
}

fn box_mesh(reader: &Reader<'_>, item: &Entity) -> Result<ReferenceMesh, String> {
    let p = reader.coordinates(reader.reference(item, 0)?, true)?;
    let [x, y, z] = [1, 2, 3].map(|i| reader.length(reader.arg(item, i)));
    let (x, y, z) = (x?, y?, z?);
    let outline = [[0., 0.], [x, 0.], [x, y], [0., y]];
    let (positions, triangles) =
        suffix(suffix(Body::prism(&outline, z, Point3(p)))?.tessellation_f64())?;
    Ok(ReferenceMesh {
        positions,
        triangles,
    })
}

fn indexed(reader: &Reader<'_>, item: &Entity) -> Result<ReferenceMesh, String> {
    let coords = reader.reference(item, 0)?;
    let rows = reader
        .arg(coords, 0)
        .as_list()
        .ok_or("нет списка координат")?;
    if rows.len() > MAX_TRIANGLES * 3 {
        return Err("слишком много вершин".into());
    }
    let mut mesh = ReferenceMesh {
        positions: rows
            .iter()
            .map(|v| coordinates(reader, v))
            .collect::<Result<_, _>>()?,
        ..Default::default()
    };
    let (faces, mapping) = if item.kind == "IFCTRIANGULATEDFACESET" {
        (3, 4)
    } else {
        (2, 3)
    };
    let mapping = if reader.arg(item, mapping).as_list().is_some() {
        Some(indices(reader.arg(item, mapping), mesh.positions.len())?)
    } else {
        None
    };
    let read = |v| {
        let mut out = indices(v, mapping.as_ref().map_or(rows.len(), Vec::len))?;
        if let Some(mapping) = &mapping {
            out.iter_mut().for_each(|i| *i = mapping[*i as usize]);
        }
        Ok::<_, String>(out)
    };
    let list = reader.arg(item, faces).as_list().ok_or("нет граней")?;
    if list.len() > MAX_TRIANGLES {
        return Err("слишком много граней".into());
    }
    for f in list {
        if mesh.triangles.len() >= MAX_TRIANGLES {
            return Err("слишком много треугольников".into());
        }
        if item.kind == "IFCTRIANGULATEDFACESET" {
            let t: [u32; 3] = read(f)?.try_into().map_err(|_| "ожидался треугольник")?;
            mesh.triangles.push(t);
        } else {
            let f = reader.get(f.as_ref().ok_or("нет ссылки на грань")?)?;
            let mut rings = vec![read(reader.arg(f, 0))?];
            if f.kind == "IFCINDEXEDPOLYGONALFACEWITHVOIDS" {
                for loop_indices in reader.arg(f, 1).as_list().ok_or("нет отверстий грани")?
                {
                    rings.push(read(loop_indices)?);
                }
            }
            face(&mut mesh, &rings)?;
        }
    }
    Ok(mesh)
}

fn brep(reader: &Reader<'_>, item: &Entity) -> Result<ReferenceMesh, String> {
    let shell = reader.reference(item, 0)?;
    let mut mesh = ReferenceMesh::default();
    let mut point_ids = BTreeMap::new();
    for id in refs(reader.arg(shell, 0)) {
        let f = reader.get(id)?;
        let mut rings = Vec::new();
        for id in refs(reader.arg(f, 0)) {
            let bound = reader.get(id)?;
            let loop_item = reader.reference(bound, 0)?;
            if loop_item.kind != "IFCPOLYLOOP" {
                return Err("граница не IfcPolyLoop".into());
            }
            let mut ring = Vec::new();
            for id in refs(reader.arg(loop_item, 0)) {
                let next = mesh.positions.len();
                if next >= MAX_TRIANGLES * 3 {
                    return Err("слишком много вершин".into());
                }
                let index = *point_ids.entry(id).or_insert(next as u32);
                if index as usize == next {
                    mesh.positions
                        .push(reader.coordinates(reader.get(id)?, true)?);
                }
                ring.push(index);
            }
            if reader.arg(bound, 1).as_enum() == Some("F") {
                ring.reverse();
            }
            if bound.kind == "IFCFACEOUTERBOUND" {
                rings.insert(0, ring);
            } else {
                rings.push(ring);
            }
        }
        face(&mut mesh, &rings)?;
        if mesh.triangles.len() > MAX_TRIANGLES {
            return Err("слишком много треугольников".into());
        }
    }
    Ok(mesh)
}

fn representation(
    reader: &Reader<'_>,
    representation: &Entity,
    depth: usize,
    issues: &mut Vec<String>,
) -> Result<ReferenceMesh, String> {
    let mut result = ReferenceMesh::default();
    for id in refs(reader.arg(representation, 3)) {
        result.append(item_mesh(reader, reader.get(id)?, depth, issues)?)?;
    }
    if result.triangles.is_empty() {
        return Err("нет сетки представления".into());
    }
    Ok(result)
}

fn item_mesh(
    reader: &Reader<'_>,
    item: &Entity,
    depth: usize,
    issues: &mut Vec<String>,
) -> Result<ReferenceMesh, String> {
    if depth > 16 {
        return Err("слишком глубокая вложенность представлений".into());
    }
    match item.kind.as_str() {
        "IFCEXTRUDEDAREASOLID" => extruded(reader, item),
        "IFCTRIANGULATEDFACESET" | "IFCPOLYGONALFACESET" => indexed(reader, item),
        "IFCFACETEDBREP" => brep(reader, item),
        "IFCBOUNDINGBOX" => box_mesh(reader, item),
        "IFCBOOLEANCLIPPINGRESULT" => {
            issues.push("срез IfcBooleanClippingResult не применён, показано исходное тело".into());
            item_mesh(reader, reader.reference(item, 1)?, depth + 1, issues)
        }
        "IFCMAPPEDITEM" => {
            let map = reader.reference(item, 0)?;
            let source = reader.placement3d(reader.reference(map, 0)?)?;
            let target = reader.reference(item, 1)?;
            let scale = reader.arg(target, 3).as_f64().unwrap_or(1.);
            if !(scale.is_finite() && scale > 0.) {
                return Err("неверный масштаб копии".into());
            }
            let target_frame = reader.operator3d_with_scale(target, true)?;
            let mut mesh = representation(reader, reader.reference(map, 1)?, depth + 1, issues)?;
            mesh.transform(|p| target_frame.apply(inverse(source).apply(p).map(|v| v * scale)));
            Ok(mesh)
        }
        other => Err(format!("геометрия {other} не поддерживается")),
    }
}

fn product_mesh(
    reader: &Reader<'_>,
    e: &Entity,
    issues: &mut Vec<String>,
) -> Result<ReferenceMesh, String> {
    let shape = reader.reference(e, 6)?;
    let reps: Vec<_> = refs(reader.arg(shape, 2))
        .filter_map(|id| reader.get(id).ok())
        .collect();
    let mut result = ReferenceMesh::default();
    let mut reason = "нет представления Body".to_owned();
    for rep in &reps {
        if reader
            .arg(rep, 1)
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("Body"))
        {
            match representation(reader, rep, 0, issues) {
                Ok(mesh) => result.append(mesh)?,
                Err(error) => {
                    reason = error;
                    issues.push(reason.clone());
                }
            }
        }
    }
    if !result.triangles.is_empty() {
        return Ok(result);
    }
    for rep in reps {
        for id in refs(reader.arg(rep, 3)) {
            let item = reader.get(id)?;
            if item.kind == "IFCBOUNDINGBOX" {
                issues.push("вместо тела показан IfcBoundingBox".into());
                return box_mesh(reader, item);
            }
        }
    }
    Err(reason)
}

fn project_context(reader: &Reader<'_>, file: &File) -> Option<u64> {
    let project = file.entities.values().find(|e| e.kind == "IFCPROJECT")?;
    refs(reader.arg(project, 7)).find(|id| {
        reader.get(*id).is_ok_and(|e| {
            e.kind == "IFCGEOMETRICREPRESENTATIONCONTEXT" && reader.arg(e, 2).as_f64() == Some(3.)
        })
    })
}

/// Reads the map settings for configuring the host model, without importing parts.
pub fn file_crs(raw: &[u8]) -> Result<Option<ReferenceCrs>, String> {
    let file = step::parse(&step::decode(raw)?)?;
    let reader = Reader {
        file: &file,
        scale: length_scale(&file, &mut ImportReport::default()),
    };
    map_crs(&reader, &file, project_context(&reader, &file))
}

fn product(e: &Entity) -> bool {
    if !e.kind.starts_with("IFC")
        || e.kind.starts_with("IFCREL")
        || e.kind.ends_with("TYPE")
        || matches!(
            e.kind.as_str(),
            "IFCPROJECT"
                | "IFCPROJECTLIBRARY"
                | "IFCSITE"
                | "IFCBUILDING"
                | "IFCBUILDINGSTOREY"
                | "IFCPROPERTYSET"
                | "IFCELEMENTQUANTITY"
                | "IFCSPACE"
                | "IFCOPENINGELEMENT"
                | "IFCANNOTATION"
                | "IFCGRID"
        )
        || e.args.len() < 7
    {
        return false;
    }
    matches!(e.args[5], Value::Null | Value::Ref(_))
        && matches!(e.args[6], Value::Null | Value::Ref(_))
}

struct ProductData {
    parents: BTreeMap<u64, u64>,
    sets: BTreeMap<u64, Vec<u64>>,
    properties: BTreeMap<u64, BTreeMap<String, String>>,
}

impl ProductData {
    fn new(reader: &Reader<'_>, file: &File) -> Self {
        let mut data = Self {
            parents: BTreeMap::new(),
            sets: BTreeMap::new(),
            properties: BTreeMap::new(),
        };
        for e in file.entities.values() {
            match e.kind.as_str() {
                "IFCRELCONTAINEDINSPATIALSTRUCTURE" | "IFCRELAGGREGATES" | "IFCRELNESTS" => {
                    let (p, items) = if e.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE" {
                        (5, 4)
                    } else {
                        (4, 5)
                    };
                    if let Some(parent) = reader.arg(e, p).as_ref() {
                        for child in refs(reader.arg(e, items)) {
                            if e.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE" {
                                data.parents.insert(child, parent);
                            } else {
                                data.parents.entry(child).or_insert(parent);
                            }
                        }
                    }
                }
                "IFCRELDEFINESBYPROPERTIES" | "IFCRELDEFINESBYTYPE" => {
                    let mut sets = Vec::new();
                    match reader.arg(e, 5) {
                        Value::Ref(i) if e.kind == "IFCRELDEFINESBYTYPE" => {
                            if let Ok(ty) = reader.get(*i) {
                                sets.extend(refs(reader.arg(ty, 5)));
                            }
                        }
                        Value::Ref(i) => sets.push(*i),
                        Value::Typed(_, v) => sets.extend(refs(v)),
                        _ => {}
                    }
                    for i in sets {
                        if let Ok(set) = reader.get(i) {
                            data.properties
                                .entry(i)
                                .or_insert_with(|| flatten_properties(reader, set));
                            for item in refs(reader.arg(e, 4)) {
                                let dest = data.sets.entry(item).or_default();
                                // Occurrence values override type defaults.
                                if e.kind == "IFCRELDEFINESBYTYPE" {
                                    dest.insert(0, i);
                                } else {
                                    dest.push(i);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        data
    }

    fn storey(&self, reader: &Reader<'_>, mut id: u64) -> Option<String> {
        for _ in 0..64 {
            id = *self.parents.get(&id)?;
            let e = reader.get(id).ok()?;
            if e.kind == "IFCBUILDINGSTOREY" {
                return reader.arg(e, 2).as_str().map(str::to_owned);
            }
        }
        None
    }
}

pub fn decode(
    raw: &[u8],
    project: &Project,
    placement: ReferencePlacement,
) -> Result<ReferenceScene, String> {
    let file = step::parse(&step::decode(raw)?)?;
    if !file.schema.iter().any(|s| {
        s.eq_ignore_ascii_case("IFC2X3")
            || s.eq_ignore_ascii_case("IFC4")
            || s.eq_ignore_ascii_case("IFC4X3_ADD2")
    }) {
        return Err(format!(
            "Схема {:?} не поддерживается для опорных моделей",
            file.schema
        ));
    }
    let mut import_report = ImportReport::default();
    let reader = Reader {
        file: &file,
        scale: length_scale(&file, &mut import_report),
    };
    let mut report = import_report.issues;
    let context = project_context(&reader, &file);
    let world = context
        .and_then(|id| reader.get(id).ok())
        .and_then(|e| reader.reference(e, 4).ok())
        .map(|e| reader.placement3d(e))
        .transpose()?
        .unwrap_or(Transform::IDENTITY);
    let map = map_crs(&reader, &file, context).unwrap_or_else(|error| {
        report.push(format!("Переход к координатам площадки: {error}"));
        None
    });
    let shared_map = match (&project.reference_crs, &map) {
        (Some(host), Some(source)) if host.name.trim().eq_ignore_ascii_case(source.name.trim()) => {
            suffix(host.validate())?;
            Some((host, source))
        }
        (Some(_), Some(_)) => {
            report.push("Системы координат различаются; использовано размещение площадки, репроекция не выполнялась".into());
            None
        }
        _ => None,
    };
    let site = file
        .entities
        .values()
        .find(|e| e.kind == "IFCSITE")
        .and_then(|e| reader.arg(e, 5).as_ref())
        .map(|id| reader.local_placement(reader.get(id)?, 0))
        .transpose()
        .unwrap_or_else(|e| {
            report.push(e);
            None
        })
        .unwrap_or(Transform::IDENTITY);
    let place = |p| {
        if let Some((host, source)) = shared_map {
            // Conversion is attached to the context's world coordinate system.
            host.from_map(source.to_map(world.inverse_point(p)))
        } else {
            world.apply(p)
        }
    };
    let mut anchor = place(site.origin);
    let meta = ProductData::new(&reader, &file);
    let mut objects = BTreeMap::new();
    let mut total = 0;
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (&id, e) in &file.entities {
        if !product(e) {
            continue;
        }
        let Some(guid) = reader.arg(e, 0).as_str().filter(|v| step::valid_guid(v)) else {
            continue;
        };
        if objects.contains_key(guid) {
            report.push(format!("{guid}: повторный GlobalId пропущен"));
            continue;
        }
        let mut issues = Vec::new();
        let geometry = (|| {
            let frame = reader
                .arg(e, 5)
                .as_ref()
                .map(|id| reader.local_placement(reader.get(id)?, 0))
                .transpose()?
                .unwrap_or(Transform::IDENTITY);
            let mut mesh = product_mesh(&reader, e, &mut issues)?;
            mesh.transform(|p| place(frame.apply(p)));
            if mesh
                .positions
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e15)
            {
                return Err("недопустимые координаты сетки".to_owned());
            }
            Ok(mesh)
        })();
        let mesh = match geometry {
            Ok(mesh) => mesh,
            Err(error) => {
                issues.push(error);
                ReferenceMesh::default()
            }
        };
        total += mesh.triangles.len();
        if total > MAX_TRIANGLES {
            return Err("Превышен предел треугольников опорной модели".into());
        }
        for p in &mesh.positions {
            for (i, p) in p.iter().enumerate() {
                bounds.0[i] = bounds.0[i].min(*p);
                bounds.1[i] = bounds.1[i].max(*p);
            }
        }
        report.extend(
            issues
                .into_iter()
                .map(|s| format!("{} {guid}: {s}", e.kind)),
        );
        let properties = meta
            .sets
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|i| meta.properties.get(i))
            .flat_map(|p| p.iter().map(|(k, v)| (k.clone(), v.clone())))
            .collect();
        let geometry_hash = mesh.fingerprint();
        objects.insert(
            guid.into(),
            ReferenceObject {
                class: e.kind.clone(),
                name: reader.arg(e, 2).as_str().unwrap_or("").into(),
                storey: meta.storey(&reader, id),
                properties,
                mesh,
                geometry_hash,
            },
        );
    }
    if Point3(anchor).distance(Point3([0.; 3])) <= ALIGNMENT_PROMPT_MM && total > 0 {
        let nearest = std::array::from_fn(|i| 0_f64.clamp(bounds.0[i], bounds.1[i]));
        if Point3(nearest).distance(Point3([0.; 3])) > ALIGNMENT_PROMPT_MM {
            anchor = std::array::from_fn(|i| (bounds.0[i] + bounds.1[i]) * 0.5);
        }
    }
    for object in objects.values_mut() {
        object.mesh.transform(|p| {
            let p = if placement.align_origin {
                std::array::from_fn(|i| p[i] - anchor[i])
            } else {
                p
            };
            placement.apply(p)
        });
    }
    report.insert(
        0,
        format!(
            "{}: объектов {}, треугольников {total}",
            file.schema.join(", "),
            objects.len()
        ),
    );
    Ok(ReferenceScene {
        sha256: Sha256::digest(raw)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        shared_origin_mm: anchor,
        objects,
        report,
    })
}

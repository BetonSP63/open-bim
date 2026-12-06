use crate::{Error, Version, ViewLink, error};
use open_bim_model::bcf::{
    ComponentVisibility, Topic, TopicComment, ViewCamera, ViewPlane, ViewProjection, Viewpoint,
};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::BTreeSet;
use std::fmt::Write as _;

type N<'a, 'input> = Node<'a, 'input>;

pub(crate) fn guid_valid(guid: &str) -> bool {
    guid.len() == 36
        && guid.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn ifc_valid(s: &str) -> bool {
    s.len() == 22
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
}

fn doc(data: &[u8]) -> Result<Document<'_>, Error> {
    let source =
        std::str::from_utf8(data).map_err(|e| error(format!("BCF должен быть в UTF-8: {e}")))?;
    Document::parse_with_options(
        source,
        ParsingOptions {
            nodes_limit: 250_000,
            ..Default::default()
        },
    )
    .map_err(|e| error(format!("Ошибка XML BCF: {e}")))
}

fn name<'a>(n: N<'_, 'a>) -> &'a str {
    n.tag_name().name()
}

fn children<'a, 'i>(n: N<'a, 'i>, tag: &'a str) -> impl Iterator<Item = N<'a, 'i>> {
    n.children()
        .filter(move |n| n.has_tag_name(tag) && n.tag_name().namespace().is_none())
}

fn child<'a, 'i>(n: N<'a, 'i>, tag: &str) -> Option<N<'a, 'i>> {
    n.children()
        .find(|n| n.has_tag_name(tag) && n.tag_name().namespace().is_none())
}

fn value(n: N<'_, '_>, tag: &str) -> Option<String> {
    child(n, tag).map(|p| {
        p.children()
            .filter_map(|t| t.is_text().then(|| t.text()).flatten())
            .collect()
    })
}

fn attribute(n: N<'_, '_>, tag: &str) -> Option<String> {
    n.attribute(tag).map(str::to_owned)
}

fn guid(n: N<'_, '_>) -> Result<String, Error> {
    attribute(n, "Guid")
        .filter(|s| guid_valid(s))
        .ok_or_else(|| error(format!("Неверный GUID BCF: {}", name(n))))
}

fn required(n: N<'_, '_>, tag: &str) -> Result<String, Error> {
    value(n, tag).ok_or_else(|| error(format!("Отсутствует поле BCF {tag}")))
}

fn checked_root<'a, 'i>(doc: &'a Document<'i>, tag: &str) -> Result<N<'a, 'i>, Error> {
    let root = doc.root_element();
    if root.has_tag_name(tag) && root.tag_name().namespace().is_none() {
        Ok(root)
    } else {
        Err(error(format!("Не найден корневой элемент BCF {tag}")))
    }
}

pub(crate) fn version(data: &[u8], unsupported: &mut Vec<String>) -> Result<Version, Error> {
    let d = doc(data)?;
    let root = checked_root(&d, "Version")?;
    Report {
        file: "bcf.version",
        unsupported,
    }
    .inspect(root, &[], &["VersionId"]);
    match root.attribute("VersionId") {
        Some("2.1") => Ok(Version::V21),
        Some("3.0") => Ok(Version::V30),
        _ => Err(error("Поддерживаются только BCF 2.1 и 3.0")),
    }
}

struct Report<'a> {
    file: &'a str,
    unsupported: &'a mut Vec<String>,
}

impl Report<'_> {
    fn path(&mut self, n: N<'_, '_>, suffix: &str) {
        let mut path: Vec<_> = n.ancestors().filter(Node::is_element).map(name).collect();
        path.reverse();
        self.unsupported
            .push(format!("{}:{}{suffix}", self.file, path.join("/")));
    }

    fn inspect(&mut self, n: N<'_, '_>, tags: &[&str], attrs: &[&str]) {
        for c in n.children().filter(Node::is_element) {
            if c.tag_name().namespace().is_some() || !tags.contains(&name(c)) {
                self.path(c, "");
            }
        }
        for a in n.attributes() {
            if a.namespace().is_some() || !attrs.contains(&a.name()) {
                self.path(n, &format!("/@{}", a.name()));
            }
        }
    }

    fn scalars(&mut self, n: N<'_, '_>, tags: &[&str]) {
        for c in n
            .children()
            .filter(Node::is_element)
            .filter(|c| tags.contains(&name(*c)))
        {
            self.inspect(c, &[], &[]);
        }
    }
}

pub(crate) fn read_markup(
    bytes: &[u8],
    version: Version,
    file: &str,
    unsupported: &mut Vec<String>,
) -> Result<(Topic, Vec<ViewLink>), Error> {
    let d = doc(bytes)?;
    let root = checked_root(&d, "Markup")?;
    let t = child(root, "Topic").ok_or_else(|| error("Нет Topic в markup.bcf"))?;
    let mut report = Report { file, unsupported };
    let modern = version == Version::V30;
    report.inspect(
        root,
        if modern {
            &["Topic"]
        } else {
            &["Topic", "Comment", "Viewpoints"]
        },
        &[],
    );
    let scalars = [
        "Title",
        "Priority",
        "CreationDate",
        "CreationAuthor",
        "ModifiedDate",
        "ModifiedAuthor",
        "DueDate",
        "AssignedTo",
        "Description",
    ];
    let mut tags = scalars.to_vec();
    tags.push("Labels");
    if modern {
        tags.extend(["Comments", "Viewpoints"]);
    }
    report.inspect(t, &tags, &["Guid", "TopicStatus", "TopicType"]);
    report.scalars(t, &scalars);
    let comments = if modern {
        child(t, "Comments")
            .into_iter()
            .flat_map(|c| {
                report.inspect(c, &["Comment"], &[]);
                children(c, "Comment")
            })
            .collect::<Vec<_>>()
    } else {
        children(root, "Comment").collect()
    };
    let comments = comments
        .into_iter()
        .map(|n| {
            let fields = [
                "Date",
                "Author",
                "Comment",
                "ModifiedDate",
                "ModifiedAuthor",
            ];
            report.inspect(
                n,
                &[
                    "Date",
                    "Author",
                    "Comment",
                    "Viewpoint",
                    "ModifiedDate",
                    "ModifiedAuthor",
                ],
                &["Guid"],
            );
            report.scalars(n, &fields);
            if let Some(v) = child(n, "Viewpoint") {
                report.inspect(v, &[], &["Guid"]);
            }
            Ok(TopicComment {
                guid: guid(n)?,
                author: required(n, "Author")?,
                date: required(n, "Date")?,
                text: value(n, "Comment").unwrap_or_default(),
                viewpoint: child(n, "Viewpoint").map(guid).transpose()?,
                modified_date: value(n, "ModifiedDate"),
                modified_author: value(n, "ModifiedAuthor"),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let labels = if modern {
        child(t, "Labels")
            .into_iter()
            .flat_map(|l| {
                report.inspect(l, &["Label"], &[]);
                report.scalars(l, &["Label"]);
                children(l, "Label")
            })
            .map(|n| n.text().unwrap_or("").to_owned())
            .collect()
    } else {
        report.scalars(t, &["Labels"]);
        children(t, "Labels")
            .map(|n| n.text().unwrap_or("").to_owned())
            .collect()
    };
    let views = if modern {
        child(t, "Viewpoints")
            .into_iter()
            .flat_map(|v| {
                report.inspect(v, &["ViewPoint"], &[]);
                children(v, "ViewPoint")
            })
            .collect::<Vec<_>>()
    } else {
        children(root, "Viewpoints").collect()
    };
    let mut view_ids = BTreeSet::new();
    let views = views
        .into_iter()
        .map(|n| {
            report.inspect(n, &["Viewpoint", "Snapshot"], &["Guid"]);
            report.scalars(n, &["Viewpoint", "Snapshot"]);
            let id = guid(n)?;
            if !view_ids.insert(id.to_ascii_lowercase()) {
                return Err(error(format!("Повтор GUID ракурса BCF: {id}")));
            }
            Ok((
                Viewpoint {
                    guid: id,
                    ..Default::default()
                },
                value(n, "Viewpoint"),
                value(n, "Snapshot"),
            ))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok((
        Topic {
            guid: guid(t)?,
            title: required(t, "Title")?,
            status: attribute(t, "TopicStatus"),
            topic_type: attribute(t, "TopicType"),
            priority: value(t, "Priority"),
            assigned_to: value(t, "AssignedTo"),
            labels,
            due_date: value(t, "DueDate"),
            description: value(t, "Description"),
            creation_author: required(t, "CreationAuthor")?,
            creation_date: required(t, "CreationDate")?,
            modified_author: value(t, "ModifiedAuthor"),
            modified_date: value(t, "ModifiedDate"),
            comments,
            viewpoints: Vec::new(),
        },
        views,
    ))
}

fn read_components(n: N<'_, '_>, report: &mut Report<'_>) -> Vec<String> {
    report.inspect(n, &["Component"], &[]);
    children(n, "Component")
        .filter_map(|c| {
            report.inspect(c, &[], &["IfcGuid"]);
            if let Some(g) = attribute(c, "IfcGuid").filter(|s| ifc_valid(s)) {
                Some(g)
            } else {
                report.path(c, "/@IfcGuid");
                None
            }
        })
        .collect()
}

fn number(n: N<'_, '_>, key: &str) -> Result<f64, Error> {
    required(n, key)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| error(format!("Неверное число BCF: {key}")))
}

fn vector(n: N<'_, '_>, key: &str, scale: f64, report: &mut Report<'_>) -> Result<[f64; 3], Error> {
    let p = child(n, key).ok_or_else(|| error(format!("Отсутствует вектор BCF: {key}")))?;
    report.inspect(p, &["X", "Y", "Z"], &[]);
    report.scalars(p, &["X", "Y", "Z"]);
    let xyz = [
        number(p, "X")? * scale,
        number(p, "Y")? * scale,
        number(p, "Z")? * scale,
    ];
    if xyz.iter().any(|x| !x.is_finite()) {
        return Err(error(format!("Слишком большая координата BCF: {key}")));
    }
    Ok(xyz)
}

pub(crate) fn read_view(
    bytes: &[u8],
    version: Version,
    file: &str,
    unsupported: &mut Vec<String>,
) -> Result<Viewpoint, Error> {
    let d = doc(bytes)?;
    let n = checked_root(&d, "VisualizationInfo")?;
    let mut report = Report { file, unsupported };
    report.inspect(
        n,
        &[
            "Components",
            "OrthogonalCamera",
            "PerspectiveCamera",
            "ClippingPlanes",
        ],
        &["Guid"],
    );
    let mut view = Viewpoint {
        guid: guid(n)?,
        ..Default::default()
    };
    if let Some(c) = child(n, "Components") {
        report.inspect(c, &["Selection", "Visibility"], &[]);
        if let Some(s) = child(c, "Selection") {
            view.selected = read_components(s, &mut report);
        }
        if let Some(v) = child(c, "Visibility") {
            report.inspect(v, &["Exceptions"], &["DefaultVisibility"]);
            let default_visible = match v.attribute("DefaultVisibility") {
                Some("true" | "1") => true,
                Some("false" | "0") | None => false,
                Some(_) => return Err(error("Неверное значение DefaultVisibility")),
            };
            let exceptions = child(v, "Exceptions")
                .map(|e| read_components(e, &mut report))
                .unwrap_or_default();
            view.visibility = Some(ComponentVisibility {
                default_visible,
                exceptions,
            });
        }
    }
    let orthogonal = child(n, "OrthogonalCamera");
    let perspective = child(n, "PerspectiveCamera");
    if orthogonal.is_some() && perspective.is_some() {
        return Err(error("Ракурс BCF содержит две камеры"));
    }
    if let Some(c) = orthogonal.or(perspective) {
        let key = if orthogonal.is_some() {
            "ViewToWorldScale"
        } else {
            "FieldOfView"
        };
        let mut tags = vec!["CameraViewPoint", "CameraDirection", "CameraUpVector", key];
        if version == Version::V30 {
            tags.push("AspectRatio");
        }
        report.inspect(c, &tags, &[]);
        report.scalars(c, &[key, "AspectRatio"]);
        let magnitude = number(c, key)?;
        let projection = if orthogonal.is_some() {
            ViewProjection::Orthogonal {
                height_m: magnitude,
            }
        } else {
            ViewProjection::Perspective {
                fov_degrees: magnitude,
            }
        };
        let aspect_ratio = if version == Version::V30 {
            Some(number(c, "AspectRatio")?)
        } else {
            None
        };
        view.camera = Some(ViewCamera {
            eye_m: vector(c, "CameraViewPoint", 1.0, &mut report)?,
            direction: vector(c, "CameraDirection", 1.0, &mut report)?,
            up: vector(c, "CameraUpVector", 1.0, &mut report)?,
            projection,
            aspect_ratio,
        });
    } else if version == Version::V30 {
        return Err(error("Ракурс BCF 3.0 не содержит камеры"));
    }
    if let Some(p) = child(n, "ClippingPlanes") {
        report.inspect(p, &["ClippingPlane"], &[]);
        for plane in children(p, "ClippingPlane") {
            report.inspect(plane, &["Location", "Direction"], &[]);
            view.clipping_planes.push(ViewPlane {
                location_m: vector(plane, "Location", 1.0, &mut report)?,
                direction: vector(plane, "Direction", 1.0, &mut report)?,
            });
        }
    }
    Ok(view)
}

fn escaped(s: &str) -> std::borrow::Cow<'_, str> {
    // Character references preserve carriage returns through XML normalization.
    quick_xml::escape::escape(s)
}

fn element(out: &mut String, tag: &str, text: &str) {
    let text = escaped(text);
    write!(out, "<{tag}>{}</{tag}>", text.replace('\r', "&#13;")).expect("write string");
}

fn optional(out: &mut String, tag: &str, text: Option<&str>, modern: bool) -> Result<(), Error> {
    if let Some(text) = text {
        if modern && text.trim().is_empty() {
            return Err(error(format!("Поле BCF 3.0 {tag} не должно быть пустым")));
        }
        element(out, tag, text);
    }
    Ok(())
}

pub(crate) fn markup(t: &Topic, version: Version) -> Result<String, Error> {
    let modern = version == Version::V30;
    let mut out = format!("<Markup><Topic Guid=\"{}\"", t.guid);
    for (attr, text) in [("TopicType", &t.topic_type), ("TopicStatus", &t.status)] {
        if let Some(s) = text {
            if modern && s.trim().is_empty() {
                return Err(error(format!("Поле BCF 3.0 {attr} не должно быть пустым")));
            }
            write!(
                out,
                " {attr}=\"{}\"",
                escaped(s)
                    .replace('\t', "&#9;")
                    .replace('\r', "&#13;")
                    .replace('\n', "&#10;")
            )
            .expect("write string");
        } else if modern {
            return Err(error(format!("Для BCF 3.0 заполните {attr}")));
        }
    }
    out.push('>');
    optional(&mut out, "Title", Some(&t.title), modern)?;
    optional(&mut out, "Priority", t.priority.as_deref(), modern)?;
    if modern && !t.labels.is_empty() {
        out.push_str("<Labels>");
    }
    for label in &t.labels {
        optional(
            &mut out,
            if modern { "Label" } else { "Labels" },
            Some(label),
            modern,
        )?;
    }
    if modern && !t.labels.is_empty() {
        out.push_str("</Labels>");
    }
    for (tag, text) in [
        ("CreationDate", Some(t.creation_date.as_str())),
        ("CreationAuthor", Some(t.creation_author.as_str())),
        ("ModifiedDate", t.modified_date.as_deref()),
        ("ModifiedAuthor", t.modified_author.as_deref()),
        ("DueDate", t.due_date.as_deref()),
        ("AssignedTo", t.assigned_to.as_deref()),
        ("Description", t.description.as_deref()),
    ] {
        optional(&mut out, tag, text, modern)?;
    }
    if !modern {
        out.push_str("</Topic>");
    }
    let mut view_ids = BTreeSet::new();
    for v in &t.viewpoints {
        if !guid_valid(&v.guid) || !view_ids.insert(v.guid.to_ascii_lowercase()) {
            return Err(error(format!(
                "Неверный или повторный GUID ракурса BCF: {}",
                v.guid
            )));
        }
        if v.camera.is_none()
            && (v.visibility.is_some() || !v.selected.is_empty() || !v.clipping_planes.is_empty())
            && modern
        {
            return Err(error(
                "Для экспорта компонентов или сечения BCF 3.0 нужна камера",
            ));
        }
    }
    let mut comment_ids = BTreeSet::new();
    if modern && !t.comments.is_empty() {
        out.push_str("<Comments>");
    }
    for c in &t.comments {
        if !guid_valid(&c.guid) || !comment_ids.insert(c.guid.to_ascii_lowercase()) {
            return Err(error(format!(
                "Неверный или повторный GUID комментария BCF: {}",
                c.guid
            )));
        }
        write!(out, "<Comment Guid=\"{}\">", c.guid).expect("write string");
        optional(&mut out, "Date", Some(&c.date), modern)?;
        optional(&mut out, "Author", Some(&c.author), modern)?;
        if !modern || !c.text.is_empty() {
            optional(&mut out, "Comment", Some(&c.text), modern)?;
        }
        if let Some(id) = &c.viewpoint {
            if !guid_valid(id) {
                return Err(error(format!(
                    "Неверный GUID ракурса комментария BCF: {id}"
                )));
            }
            write!(out, "<Viewpoint Guid=\"{id}\"/>").expect("write string");
        }
        optional(&mut out, "ModifiedDate", c.modified_date.as_deref(), modern)?;
        optional(
            &mut out,
            "ModifiedAuthor",
            c.modified_author.as_deref(),
            modern,
        )?;
        out.push_str("</Comment>");
    }
    if modern && !t.comments.is_empty() {
        out.push_str("</Comments>");
    }
    if modern && !t.viewpoints.is_empty() {
        out.push_str("<Viewpoints>");
    }
    let node = if modern { "ViewPoint" } else { "Viewpoints" };
    for v in &t.viewpoints {
        write!(out, "<{node} Guid=\"{}\">", v.guid).expect("write string");
        if has_view_file(v) {
            element(&mut out, "Viewpoint", &format!("{}.bcfv", v.guid));
        }
        if !v.snapshot_png.is_empty() {
            element(&mut out, "Snapshot", &format!("{}.png", v.guid));
        }
        write!(out, "</{node}>").expect("write string");
    }
    if modern && !t.viewpoints.is_empty() {
        out.push_str("</Viewpoints>");
    }
    if modern {
        out.push_str("</Topic>");
    }
    out.push_str("</Markup>");
    doc(out.as_bytes())?;
    Ok(out)
}

pub(crate) fn has_view_file(v: &Viewpoint) -> bool {
    v.camera.is_some()
        || v.visibility.is_some()
        || !v.selected.is_empty()
        || !v.clipping_planes.is_empty()
}

fn xyz(out: &mut String, tag: &str, coordinates: [f64; 3], scale: f64) -> Result<(), Error> {
    if !coordinates.iter().all(|x| x.is_finite()) {
        return Err(error(format!("Неверная координата BCF {tag}")));
    }
    let [x, y, z] = coordinates.map(|v| v * scale);
    write!(out, "<{tag}><X>{x}</X><Y>{y}</Y><Z>{z}</Z></{tag}>").expect("write string");
    Ok(())
}

fn write_components(out: &mut String, tag: &str, guids: &[String]) -> Result<(), Error> {
    if guids.is_empty() {
        return Ok(());
    }
    write!(out, "<{tag}>").expect("write string");
    for id in guids {
        if !ifc_valid(id) {
            return Err(error(format!("Неверный IFC GlobalId: {id}")));
        }
        write!(out, "<Component IfcGuid=\"{id}\"/>").expect("write string");
    }
    write!(out, "</{tag}>").expect("write string");
    Ok(())
}

pub(crate) fn view(v: &Viewpoint, version: Version) -> Result<String, Error> {
    let modern = version == Version::V30;
    let mut out = format!("<VisualizationInfo Guid=\"{}\">", v.guid);
    if !v.selected.is_empty() || v.visibility.is_some() {
        out.push_str("<Components>");
        write_components(&mut out, "Selection", &v.selected)?;
        if let Some(vis) = &v.visibility {
            write!(
                out,
                "<Visibility DefaultVisibility=\"{}\">",
                vis.default_visible
            )
            .expect("write string");
            write_components(&mut out, "Exceptions", &vis.exceptions)?;
            out.push_str("</Visibility>");
        } else if !modern {
            return Err(error("Для выделения BCF 2.1 укажите видимость компонентов"));
        }
        out.push_str("</Components>");
    }
    if let Some(c) = &v.camera {
        let (tag, key, size) = match c.projection {
            ViewProjection::Orthogonal { height_m } if height_m.is_finite() && height_m > 0.0 => {
                ("OrthogonalCamera", "ViewToWorldScale", height_m)
            }
            ViewProjection::Perspective { fov_degrees }
                if if modern {
                    (0.0..180.0).contains(&fov_degrees) && fov_degrees != 0.0
                } else {
                    (45.0..=60.0).contains(&fov_degrees)
                } =>
            {
                ("PerspectiveCamera", "FieldOfView", fov_degrees)
            }
            _ => {
                return Err(error(
                    "Неверный масштаб или угол зрения для этой версии BCF",
                ));
            }
        };
        write!(out, "<{tag}>").expect("write string");
        xyz(&mut out, "CameraViewPoint", c.eye_m, 1.0)?;
        xyz(&mut out, "CameraDirection", c.direction, 1.0)?;
        xyz(&mut out, "CameraUpVector", c.up, 1.0)?;
        element(&mut out, key, &size.to_string());
        if modern {
            let aspect = c.aspect_ratio.unwrap_or(1.0);
            if !aspect.is_finite() || aspect <= 0.0 {
                return Err(error("Неверный AspectRatio камеры BCF"));
            }
            element(&mut out, "AspectRatio", &aspect.to_string());
        }
        write!(out, "</{tag}>").expect("write string");
    }
    if !v.clipping_planes.is_empty() {
        out.push_str("<ClippingPlanes>");
        for p in &v.clipping_planes {
            out.push_str("<ClippingPlane>");
            xyz(&mut out, "Location", p.location_m, 1.0)?;
            xyz(&mut out, "Direction", p.direction, 1.0)?;
            out.push_str("</ClippingPlane>");
        }
        out.push_str("</ClippingPlanes>");
    }
    out.push_str("</VisualizationInfo>");
    doc(out.as_bytes())?;
    Ok(out)
}

pub(crate) fn extensions(topics: &[Topic]) -> String {
    fn group<'a>(out: &mut String, group: &str, tag: &str, values: impl Iterator<Item = &'a str>) {
        let values: BTreeSet<_> = values.filter(|s| !s.trim().is_empty()).collect();
        if values.is_empty() {
            return;
        }
        write!(out, "<{group}>").expect("write string");
        for value in values {
            element(out, tag, value);
        }
        write!(out, "</{group}>").expect("write string");
    }
    let mut out = "<Extensions>".to_owned();
    group(
        &mut out,
        "TopicTypes",
        "TopicType",
        topics.iter().filter_map(|t| t.topic_type.as_deref()),
    );
    group(
        &mut out,
        "TopicStatuses",
        "TopicStatus",
        topics.iter().filter_map(|t| t.status.as_deref()),
    );
    group(
        &mut out,
        "Priorities",
        "Priority",
        topics.iter().filter_map(|t| t.priority.as_deref()),
    );
    group(
        &mut out,
        "TopicLabels",
        "TopicLabel",
        topics
            .iter()
            .flat_map(|t| t.labels.iter().map(String::as_str)),
    );
    group(
        &mut out,
        "Users",
        "User",
        topics.iter().flat_map(|t| {
            [
                Some(t.creation_author.as_str()),
                t.assigned_to.as_deref(),
                t.modified_author.as_deref(),
            ]
            .into_iter()
            .flatten()
            .chain(t.comments.iter().flat_map(|c| {
                [Some(c.author.as_str()), c.modified_author.as_deref()]
                    .into_iter()
                    .flatten()
            }))
        }),
    );
    out.push_str("</Extensions>");
    out
}

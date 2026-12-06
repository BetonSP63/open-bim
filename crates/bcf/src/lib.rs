//! Bounded BCF-XML interchange. Archive entry names are never filesystem paths.

mod xml;

use open_bim_model::bcf::{Topic, Viewpoint};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_ARCHIVE: usize = 128 * 1024 * 1024;
const MAX_ENTRY: usize = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V21,
    V30,
}

impl Version {
    fn id(self) -> &'static str {
        match self {
            Self::V21 => "2.1",
            Self::V30 => "3.0",
        }
    }
}

#[derive(Debug)]
pub struct Import {
    pub version: Version,
    pub topics: Vec<Topic>,
    /// Entry names and XML paths that were not interpreted.
    pub unsupported: Vec<String>,
}

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn error(message: impl Into<String>) -> Error {
    Error(message.into())
}

fn io_error(e: impl fmt::Display) -> Error {
    error(format!("Ошибка архива BCF: {e}"))
}

fn safe_path(path: &str) -> bool {
    !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

fn child_path(folder: &str, member: &str) -> Result<String, Error> {
    if !safe_path(member) || member.contains('/') {
        return Err(error(format!("Недопустимое имя файла BCF: {member}")));
    }
    Ok(format!("{folder}/{member}"))
}

pub fn import(bytes: &[u8]) -> Result<Import, Error> {
    if bytes.len() > MAX_ARCHIVE {
        return Err(error("Архив BCF больше 128 МБ"));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(io_error)?;
    if zip.len() > MAX_ENTRIES {
        return Err(error("Слишком много файлов BCF"));
    }
    let mut entries = BTreeMap::new();
    let mut names = Vec::new();
    let mut remaining = MAX_ARCHIVE;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(io_error)?;
        let name = file.name().map_err(io_error)?.into_owned();
        if !safe_path(name.trim_end_matches('/')) {
            return Err(error(format!("Недопустимый путь BCF: {name}")));
        }
        if file.is_dir() {
            continue;
        }
        let limit = MAX_ENTRY.min(remaining);
        if file.size() > limit as u64 {
            return Err(error(format!("Превышен размер файла BCF: {name}")));
        }
        let mut data = Vec::new();
        file.take(limit as u64 + 1)
            .read_to_end(&mut data)
            .map_err(io_error)?;
        if data.len() > limit {
            return Err(error(format!("Превышен размер файла BCF: {name}")));
        }
        remaining -= data.len();
        if name.ends_with("/markup.bcf") {
            names.push(name.clone());
        }
        if entries.insert(name.clone(), data).is_some() {
            return Err(error(format!("Повтор файла BCF: {name}")));
        }
    }
    let root = entries
        .remove("bcf.version")
        .ok_or_else(|| error("Нет bcf.version"))?;
    let mut unsupported = Vec::new();
    let version = xml::version(&root, &mut unsupported)?;
    let mut topics = Vec::with_capacity(names.len());
    let mut seen = BTreeSet::new();
    let mut used = BTreeSet::new();
    let mut snapshot_budget = MAX_ARCHIVE;
    for path in names {
        let Some((folder, _)) = path.rsplit_once('/') else {
            continue;
        };
        if !xml::guid_valid(folder) {
            continue;
        }
        let (mut topic, links) = xml::read_markup(
            &entries.remove(&path).expect("existing entry"),
            version,
            &path,
            &mut unsupported,
        )?;
        if !folder.eq_ignore_ascii_case(&topic.guid)
            || !seen.insert(topic.guid.to_ascii_lowercase())
        {
            return Err(error(format!(
                "Неоднозначный GUID замечания BCF: {}",
                topic.guid
            )));
        }
        for (mut view, viewpoint, snapshot) in links {
            if let Some(viewpoint) = viewpoint {
                let key = child_path(folder, &viewpoint)?;
                used.insert(key.clone());
                let imported = xml::read_view(
                    entries
                        .get(&key)
                        .ok_or_else(|| error(format!("Нет файла BCF: {key}")))?,
                    version,
                    &key,
                    &mut unsupported,
                )?;
                if !view.guid.eq_ignore_ascii_case(&imported.guid) {
                    return Err(error(format!(
                        "GUID ракурса не совпадает с markup.bcf: {key}"
                    )));
                }
                let guid = view.guid;
                view = Viewpoint { guid, ..imported };
            }
            if let Some(snapshot) = snapshot {
                let key = child_path(folder, &snapshot)?;
                used.insert(key.clone());
                let data = entries
                    .get(&key)
                    .ok_or_else(|| error(format!("Нет снимка BCF: {key}")))?;
                if data.starts_with(PNG) {
                    snapshot_budget = snapshot_budget
                        .checked_sub(data.len())
                        .ok_or_else(|| error("Снимки BCF занимают больше 128 МБ"))?;
                    view.snapshot_png.clone_from(data);
                } else {
                    unsupported.push(key);
                }
            }
            topic.viewpoints.push(view);
        }
        topics.push(topic);
    }
    // A catalog we can recreate exactly from the imported fields has not
    // lost extension data. Catalogs with extra fields or values are reported.
    if version == Version::V30
        && entries
            .get("extensions.xml")
            .is_some_and(|raw| raw == xml::extensions(&topics).as_bytes())
    {
        entries.remove("extensions.xml");
    }
    unsupported.extend(entries.into_keys().filter(|name| !used.contains(name)));
    Ok(Import {
        version,
        topics,
        unsupported,
    })
}

pub fn export(topics: &[Topic], version: Version) -> Result<Vec<u8>, Error> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut budget = MAX_ARCHIVE;
    let mut count = 0;
    let mut add = |name: String, data: &[u8]| -> Result<(), Error> {
        if data.len() > MAX_ENTRY.min(budget) || count == MAX_ENTRIES {
            return Err(error("Превышен размер экспорта BCF"));
        }
        budget -= data.len();
        count += 1;
        writer
            .start_file(name, SimpleFileOptions::default())
            .map_err(io_error)?;
        writer.write_all(data).map_err(io_error)
    };
    add(
        "bcf.version".into(),
        format!("<Version VersionId=\"{}\"/>", version.id()).as_bytes(),
    )?;
    if version == Version::V30 {
        add("extensions.xml".into(), xml::extensions(topics).as_bytes())?;
    }
    let mut seen = BTreeSet::new();
    for topic in topics {
        if !xml::guid_valid(&topic.guid) || !seen.insert(topic.guid.to_ascii_lowercase()) {
            return Err(error(format!(
                "Неверный или повторный GUID замечания: {}",
                topic.guid
            )));
        }
        let folder = topic.guid.to_ascii_lowercase();
        add(
            format!("{folder}/markup.bcf"),
            xml::markup(topic, version)?.as_bytes(),
        )?;
        for view in &topic.viewpoints {
            if xml::has_view_file(view) {
                add(
                    format!("{folder}/{}.bcfv", view.guid),
                    xml::view(view, version)?.as_bytes(),
                )?;
            }
            if !view.snapshot_png.is_empty() {
                if !view.snapshot_png.starts_with(PNG) {
                    return Err(error("Снимок замечания должен быть PNG"));
                }
                add(format!("{folder}/{}.png", view.guid), &view.snapshot_png)?;
            }
        }
    }
    let bytes = writer.finish().map_err(io_error)?.into_inner();
    if bytes.len() > MAX_ARCHIVE {
        return Err(error("Архив BCF больше 128 МБ"));
    }
    Ok(bytes)
}

type ViewLink = (Viewpoint, Option<String>, Option<String>);

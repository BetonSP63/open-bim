mod common;

use open_bim_bcf::{Version, export, import};
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
fn three_topics_round_trip_in_both_versions() {
    for version in [Version::V21, Version::V30] {
        let topics = common::topics(version);
        let bytes = export(&topics, version).unwrap();
        let recovered = import(&bytes).unwrap();
        assert_eq!(version, recovered.version);
        assert_eq!(topics, recovered.topics);
        assert!(recovered.unsupported.is_empty());
    }
}

fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn rejects_archive_paths_and_dtd() {
    let version = ("bcf.version", r#"<Version VersionId="3.0"/>"#);
    assert!(import(&archive(&[version, ("../fixture.ifc", "")])).is_err());
    assert!(import(&archive(&[("bcf.version", r#"<!DOCTYPE Version [<!ENTITY x SYSTEM "file:///unavailable">]><Version VersionId="&x;"/>"#)])).is_err());
}

#[test]
fn unmodeled_xml_is_reported_without_reemitting_it() {
    let report = import(&archive(&[
        ("bcf.version", r#"<Version VersionId="2.1"/>"#),
        ("01234567-abcd-4567-8abc-000000000001/markup.bcf",
         r#"<Markup><Header/><Topic Guid="01234567-abcd-4567-8abc-000000000001" Extra="x"><Title>КЖ</Title><CreationDate>2026-12-06T00:00:00Z</CreationDate><CreationAuthor>Автор</CreationAuthor><Extra><Deep/></Extra></Topic></Markup>"#),
    ])).unwrap();
    assert_eq!(report.topics[0].title, "КЖ");
    for suffix in ["Markup/Header", "Markup/Topic/Extra", "Markup/Topic/@Extra"] {
        assert!(
            report
                .unsupported
                .iter()
                .any(|entry| entry.ends_with(suffix)),
            "{suffix}"
        );
    }
    assert!(
        import(&export(&report.topics, Version::V21).unwrap())
            .unwrap()
            .unsupported
            .is_empty()
    );
}

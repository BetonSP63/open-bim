mod common;

use open_bim_bcf::{Version, export};
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
fn validates_against_official_xsd() {
    let Some(upstream) = std::env::var_os("OPEN_BIM_BCF_UPSTREAM") else {
        eprintln!("Для независимой сверки задайте OPEN_BIM_BCF_UPSTREAM (docs/help/bcf.md)");
        return;
    };
    for (version, tag) in [(Version::V21, "v2.1"), (Version::V30, "v3.0")] {
        let script =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/bcf/validate.py");
        let mut validator =
            Command::new(std::env::var_os("PYTHON").unwrap_or_else(|| "python3".into()))
                .args([script.as_os_str(), upstream.as_os_str(), tag.as_ref()])
                .stdin(Stdio::piped())
                .spawn()
                .expect("Python with lxml");
        validator
            .stdin
            .take()
            .unwrap()
            .write_all(&export(&common::topics(version), version).unwrap())
            .unwrap();
        assert!(validator.wait().unwrap().success(), "{tag}");
    }
}

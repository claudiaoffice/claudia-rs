//! Every golden file of the repository, read without knowing anything of it: all of it has to come out as unread.

use std::fs;
use std::path::{Path, PathBuf};

use claudia_office_package::{Namespace, Package, ReadLimits, XmlReader, conservation, xml_type};

xml_type! {
    /// A type that knows nothing.
    pub struct Nothing {}
}

/// The files under `folder` that `claudia-golden` has a source of.
fn sources(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, found)?;
        } else if path.file_stem().is_some_and(|stem| stem == "source") {
            found.push(path);
        }
    }
    Ok(())
}

#[test]
fn everything_in_every_golden_file_is_unread_to_a_type_that_knows_nothing() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden"),
        &mut files,
    )
    .expect("the golden files");
    assert!(files.len() > 40, "only {} golden files", files.len());
    let mut checked = 0;
    for file in files {
        let bytes = fs::read(&file).expect("a golden file");
        let package =
            Package::open(&bytes, ReadLimits::default()).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let parts = package.part_names().map(str::to_owned).collect::<Vec<_>>();
        for name in parts
            .iter()
            .filter(|name| matches!(name.rsplit('.').next(), Some("xml" | "rels")))
        {
            let part = package.read_part(name).expect("a whole part");
            let mut xml = XmlReader::from_bytes(&part, name, &ReadLimits::default());
            let root = xml.root().unwrap_or_else(|e| panic!("{}: {e}", file.display())).name;
            let namespace = Namespace::new("", root.namespace.to_string().leak());
            let lost = conservation::check::<Nothing>(&part, (&namespace, &root.local), &[])
                .unwrap_or_else(|e| panic!("{}: {name}: {e}", file.display()));
            // White space right inside the root element lays out the file.
            let lost: Vec<_> = lost
                .iter()
                .filter(|finding| !matches!(finding, conservation::Finding::BlankDropped { parent } if *parent == root))
                .collect();
            assert!(lost.is_empty(), "{}: {name}: {lost:?}", file.display());
            checked += 1;
        }
    }
    assert!(checked > 500, "only {checked} parts");
}

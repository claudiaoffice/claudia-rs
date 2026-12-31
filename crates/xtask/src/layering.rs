//! The layering check (coding standards §3): every crate of the workspace depends only on crates of the layers its own
//! may use, as `cargo metadata` tells it. The file libraries use nothing of claudia's but each other (D3243).

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;

/// The arguments of cargo that tell which crates the workspace has and what each depends on.
pub const METADATA_ARGS: [&str; 5] = ["metadata", "--no-deps", "--locked", "--format-version", "1"];

/// Crates that stand at the same height, and the layers they may use. Crates of one layer never use each other.
#[derive(Debug, Clone, Copy)]
struct Layer {
    /// What the layer is called here and in what the check says.
    name: &'static str,
    /// Its crates, those a later slice or story brings among them.
    crates: &'static [&'static str],
    /// The layers its crates may use, each further down.
    may_use: &'static [&'static str],
}

/// The layers from bottom to top (coding standards §3; `doc/notes/e18-10-architecture.md`). A crate that is in none
/// fails the check, so that whoever adds a crate says where it stands.
const LAYERS: [Layer; 17] = [
    Layer {
        name: "kernel",
        crates: &["claudia-core"],
        may_use: &[],
    },
    Layer {
        name: "exchange values",
        crates: &["claudia-exchange"],
        may_use: &[],
    },
    Layer {
        name: "protocol",
        crates: &["claudia-protocol"],
        may_use: &[],
    },
    Layer {
        name: "golden files",
        crates: &["claudia-golden"],
        may_use: &[],
    },
    Layer {
        name: "office package",
        crates: &["claudia-office-package"],
        may_use: &[],
    },
    Layer {
        name: "OpenDocument file library",
        crates: &["claudia-odf"],
        may_use: &["office package"],
    },
    Layer {
        name: "what the Microsoft formats share",
        crates: &["claudia-ooxml"],
        may_use: &["office package"],
    },
    Layer {
        name: "Microsoft file libraries",
        crates: &["claudia-docx", "claudia-xlsx", "claudia-pptx"],
        may_use: &["office package", "what the Microsoft formats share"],
    },
    Layer {
        name: "shared parts",
        crates: &["claudia-page"],
        may_use: &["kernel", "exchange values"],
    },
    Layer {
        name: "engines",
        crates: &["claudia-composes", "claudia-computes", "claudia-creates"],
        may_use: &["kernel", "exchange values", "shared parts"],
    },
    Layer {
        name: "import and export",
        crates: &["claudia-office"],
        may_use: &["kernel", "exchange values", "office package", "engines"],
    },
    Layer {
        name: "mappings",
        crates: &[
            "claudia-composes-office",
            "claudia-computes-office",
            "claudia-creates-office",
        ],
        may_use: &[
            "exchange values",
            "golden files",
            "office package",
            "OpenDocument file library",
            "what the Microsoft formats share",
            "Microsoft file libraries",
            "engines",
            "import and export",
        ],
    },
    Layer {
        name: "security",
        crates: &["claudia-encrypt", "claudia-document-file"],
        may_use: &["kernel"],
    },
    Layer {
        name: "host",
        crates: &["claudia-server"],
        may_use: &[
            "kernel",
            "exchange values",
            "protocol",
            "shared parts",
            "engines",
            "import and export",
            "mappings",
            "security",
        ],
    },
    // The only ones above the host: each holds the core in its own program (D3321).
    Layer {
        name: "desktop clients",
        crates: &["claudia-linux"],
        may_use: &["host", "protocol"],
    },
    Layer {
        name: "Python shims",
        crates: &["claudia-py"],
        may_use: &["kernel"],
    },
    Layer {
        name: "tasks",
        crates: &["xtask"],
        may_use: &["protocol"],
    },
];

/// The workspace as `cargo metadata --no-deps` tells it.
#[derive(Debug, Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

/// One crate of the workspace.
#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

/// What a crate depends on, for its tests and its build script too.
#[derive(Debug, Deserialize)]
struct Dependency {
    name: String,
    /// The folder it is in; `None` for a published crate.
    path: Option<String>,
}

impl Dependency {
    /// Whether it is a crate of this repository, also when it is taken from where crates are published (D3243).
    fn is_ours(&self) -> bool {
        self.path.is_some() || layer_of(&self.name).is_some()
    }
}

/// A crate that breaks the layering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Breach {
    /// The crate stands in no layer.
    NoLayer {
        /// The crate.
        krate: String,
    },
    /// The crate depends on one its layer may not use.
    NotBelow {
        /// The crate.
        krate: String,
        /// Its layer.
        layer: &'static str,
        /// The crate it depends on.
        dependency: String,
    },
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLayer { krate } => write!(
                f,
                "{krate} has no layer: say in crates/xtask/src/layering.rs where it stands"
            ),
            Self::NotBelow {
                krate,
                layer,
                dependency,
            } => write!(f, "{krate} ({layer}) must not depend on {dependency}"),
        }
    }
}

/// Where the workspace that `metadata`, the output of cargo with [`METADATA_ARGS`], tells of breaks the layering.
///
/// # Errors
///
/// When `metadata` is not what cargo writes.
pub fn breaches(metadata: &str) -> Result<Vec<Breach>, serde_json::Error> {
    let workspace: Metadata = serde_json::from_str(metadata)?;
    Ok(workspace.packages.iter().flat_map(breaches_of).collect())
}

fn breaches_of(package: &Package) -> Vec<Breach> {
    let krate = package.name.clone();
    let Some(layer) = layer_of(&krate) else {
        return vec![Breach::NoLayer { krate }];
    };
    // A set: cargo names a crate once for the build and once more for the tests.
    let ours: BTreeSet<&str> = package
        .dependencies
        .iter()
        .filter(|dependency| dependency.is_ours())
        .map(|dependency| dependency.name.as_str())
        .collect();
    ours.into_iter()
        .filter(|dependency| !layer_of(dependency).is_some_and(|below| layer.may_use.contains(&below.name)))
        .map(|dependency| Breach::NotBelow {
            krate: krate.clone(),
            layer: layer.name,
            dependency: dependency.to_owned(),
        })
        .collect()
}

/// The crates that map files to documents and back, those a later story brings among them.
pub(crate) fn mapping_crates() -> &'static [&'static str] {
    LAYERS
        .iter()
        .find(|layer| layer.name == "mappings")
        .map_or(&[], |layer| layer.crates)
}

fn layer_of(krate: &str) -> Option<&'static Layer> {
    LAYERS.iter().find(|layer| layer.crates.contains(&krate))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The metadata of a workspace of `packages`, each a crate and the crates of ours it depends on.
    fn metadata(packages: &[(&str, &[&str])]) -> String {
        let packages: Vec<_> = packages
            .iter()
            .map(|(name, dependencies)| {
                let dependencies: Vec<_> = dependencies
                    .iter()
                    .map(|dependency| serde_json::json!({ "name": dependency, "path": format!("/r/{dependency}") }))
                    .collect();
                serde_json::json!({ "name": name, "dependencies": dependencies })
            })
            .collect();
        serde_json::json!({ "packages": packages }).to_string()
    }

    fn said(packages: &[(&str, &[&str])]) -> Vec<String> {
        breaches(&metadata(packages))
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    const FILE_LIBRARIES: [&str; 6] = [
        "claudia-office-package",
        "claudia-ooxml",
        "claudia-odf",
        "claudia-docx",
        "claudia-xlsx",
        "claudia-pptx",
    ];

    /// Must not break: E18.10. The key risk of the file libraries: one comes to depend on claudia, and then neither
    /// its licence nor its use by others holds (D3243).
    #[test]
    fn must_not_break_a_file_library_uses_nothing_of_claudias_but_file_libraries() {
        let others = LAYERS
            .iter()
            .flat_map(|layer| layer.crates)
            .filter(|krate| !FILE_LIBRARIES.contains(krate));
        for other in others {
            for library in FILE_LIBRARIES {
                assert_eq!(said(&[(library, &[other])]).len(), 1, "{library} on {other}");
            }
        }
        assert_eq!(
            said(&[
                ("claudia-docx", &["claudia-ooxml", "claudia-office-package"]),
                ("claudia-odf", &["claudia-office-package"]),
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_engine_uses_no_other_engine_no_loss_and_no_file_format() {
        for above in ["claudia-computes", "claudia-office", "claudia-docx", "claudia-protocol"] {
            assert_eq!(
                said(&[("claudia-composes", &["claudia-core", "claudia-exchange", above])]),
                vec![format!("claudia-composes (engines) must not depend on {above}")]
            );
        }
    }

    /// What every app has is below them all, so that each can use it and it knows none of them (D3300).
    #[test]
    fn every_engine_may_use_the_page_and_the_page_uses_no_engine() {
        for engine in ["claudia-composes", "claudia-computes", "claudia-creates"] {
            assert_eq!(said(&[(engine, &["claudia-page"])]), Vec::<String>::new());
            assert_eq!(said(&[("claudia-page", &[engine])]).len(), 1, "{engine}");
        }
    }

    #[test]
    fn a_crate_without_a_layer_is_found_and_so_is_whoever_uses_it() {
        assert_eq!(
            said(&[("claudia-new", &["claudia-core"]), ("claudia-server", &["claudia-new"])]),
            vec![
                "claudia-new has no layer: say in crates/xtask/src/layering.rs where it stands",
                "claudia-server (host) must not depend on claudia-new",
            ]
        );
    }

    #[test]
    fn a_crate_of_others_is_not_the_layerings_business() {
        let metadata = r#"{"packages":[{"name":"claudia-core","dependencies":[{"name":"serde","path":null}]}]}"#;
        assert_eq!(breaches(metadata).unwrap(), Vec::new());
    }

    #[test]
    fn a_crate_of_ours_counts_once_and_also_when_it_is_published() {
        let metadata = r#"{"packages":[{"name":"claudia-composes","dependencies":[
            {"name":"claudia-docx","path":null},{"name":"claudia-docx","path":"/r/claudia-docx"}]}]}"#;
        assert_eq!(breaches(metadata).unwrap().len(), 1);
    }

    /// In the Python core, Word depended on `OpenDocument`.
    #[test]
    fn the_microsoft_formats_and_opendocument_use_nothing_of_each_other() {
        for microsoft in ["claudia-ooxml", "claudia-docx", "claudia-xlsx", "claudia-pptx"] {
            assert_eq!(said(&[(microsoft, &["claudia-odf"])]).len(), 1, "{microsoft}");
            assert_eq!(said(&[("claudia-odf", &[microsoft])]).len(), 1, "{microsoft}");
        }
    }

    #[test]
    fn what_cargo_did_not_write_is_an_error() {
        assert!(breaches("error: no manifest").is_err());
    }

    /// A layer that used itself or one above it would let a cycle through.
    #[test]
    fn each_layer_uses_only_layers_further_down_and_each_crate_stands_in_one() {
        for (height, layer) in LAYERS.iter().enumerate() {
            for used in layer.may_use {
                assert!(
                    LAYERS[..height].iter().any(|below| below.name == *used),
                    "{} uses {used}",
                    layer.name
                );
            }
            for krate in layer.crates {
                let layers = LAYERS.iter().filter(|layer| layer.crates.contains(krate)).count();
                assert_eq!(layers, 1, "{krate}");
            }
        }
    }
}

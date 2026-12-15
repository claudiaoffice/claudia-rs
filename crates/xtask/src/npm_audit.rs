//! The npm side of the dependency audit (coding standards §7): what `npm audit` reports for each npm folder, against
//! the advisories `npm-audit.toml` allows, each with its reason and the condition under which it goes.

use std::fmt;

use serde::Deserialize;

/// The file that lists the npm folders and the allowed advisories, from the repository's root.
pub const ALLOW_FILE: &str = "npm-audit.toml";

/// One advisory `npm audit` reports in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    /// Its id, such as `GHSA-g3hv-75wg-m249`.
    pub id: String,
    /// The package it is about.
    pub package: String,
    /// How bad it is: low, moderate, high or critical.
    pub severity: String,
    /// What it says.
    pub title: String,
}

/// What `npm-audit.toml` says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Policy {
    /// The folders with a `package-lock.json` to audit.
    pub folders: Vec<String>,
    /// The advisories that may be reported without failing.
    #[serde(default)]
    pub allow: Vec<Allowed>,
}

/// An advisory that may be reported in one folder, and why.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Allowed {
    /// The advisory's id.
    pub advisory: String,
    /// The folder it is allowed in.
    pub folder: String,
    /// Why it is allowed.
    pub reason: String,
    /// When the exception goes away.
    pub until: String,
}

/// Something the audit of a folder gets wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// An advisory that is not allowed.
    Reported {
        /// The folder.
        folder: String,
        /// The advisory.
        advisory: Advisory,
    },
    /// An allowed advisory that is no longer reported: the exception can go.
    NoLongerReported {
        /// The folder.
        folder: String,
        /// The advisory's id.
        advisory: String,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reported { folder, advisory } => write!(
                f,
                "{folder}: {} in {} ({}): {}; fix it, or allow it with a reason in {ALLOW_FILE}",
                advisory.id, advisory.package, advisory.severity, advisory.title
            ),
            Self::NoLongerReported { folder, advisory } => {
                write!(
                    f,
                    "{folder}: {advisory} is allowed in {ALLOW_FILE} but no longer reported; remove the exception"
                )
            }
        }
    }
}

/// Why the audit could not be read.
#[derive(Debug)]
pub enum AuditError {
    /// The output of `npm audit --json` could not be read.
    Report(serde_json::Error),
    /// `npm-audit.toml` could not be read.
    Policy(toml::de::Error),
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "cannot read the output of npm audit: {error}"),
            Self::Policy(error) => write!(f, "cannot read {ALLOW_FILE}: {error}"),
        }
    }
}

impl std::error::Error for AuditError {}

/// Reads `npm-audit.toml`.
///
/// # Errors
///
/// Fails when it is not such TOML.
pub fn policy(text: &str) -> Result<Policy, AuditError> {
    toml::from_str(text).map_err(AuditError::Policy)
}

/// The advisories in the output of `npm audit --json`, each once, sorted by id.
///
/// # Errors
///
/// Fails when the output is not such JSON.
pub fn advisories(report: &str) -> Result<Vec<Advisory>, AuditError> {
    let report: Report = serde_json::from_str(report).map_err(AuditError::Report)?;
    let mut found: Vec<Advisory> = report
        .vulnerabilities
        .into_values()
        .flat_map(|package| package.via)
        .filter_map(|via| match via {
            Via::Advisory {
                name,
                title,
                url,
                severity,
            } => Some(Advisory {
                id: url.rsplit('/').next().unwrap_or(&url).to_owned(),
                package: name,
                severity,
                title,
            }),
            Via::Package(_) => None,
        })
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found.dedup_by(|a, b| a.id == b.id);
    Ok(found)
}

/// What is wrong with the advisories `found` in `folder`, given the policy.
#[must_use]
pub fn problems(folder: &str, found: &[Advisory], policy: &Policy) -> Vec<Problem> {
    let allowed_here: Vec<&str> = policy
        .allow
        .iter()
        .filter(|a| a.folder == folder)
        .map(|a| a.advisory.as_str())
        .collect();
    let reported = found
        .iter()
        .filter(|advisory| !allowed_here.contains(&advisory.id.as_str()))
        .map(|advisory| Problem::Reported {
            folder: folder.to_owned(),
            advisory: advisory.clone(),
        });
    let stale = allowed_here
        .iter()
        .filter(|id| !found.iter().any(|advisory| advisory.id == **id))
        .map(|id| Problem::NoLongerReported {
            folder: folder.to_owned(),
            advisory: (*id).to_owned(),
        });
    reported.chain(stale).collect()
}

#[derive(Deserialize)]
struct Report {
    vulnerabilities: std::collections::BTreeMap<String, Package>,
}

#[derive(Deserialize)]
struct Package {
    via: Vec<Via>,
}

/// What a package is affected by: an advisory about it, or another package (by name) that is.
#[derive(Deserialize)]
#[serde(untagged)]
enum Via {
    Advisory {
        name: String,
        title: String,
        url: String,
        severity: String,
    },
    Package(
        #[expect(
            dead_code,
            reason = "npm names the package; the advisory is reported where it is listed"
        )]
        String,
    ),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of `npm audit --json` (version 2): a package is listed with the advisories about it, or with the
    /// names of the packages through which it is affected.
    const REPORT: &str = r#"{"auditReportVersion": 2, "vulnerabilities": {
        "minimatch": {"name": "minimatch", "severity": "moderate", "isDirect": false, "via": [
            {"source": 1, "name": "minimatch", "title": "minimatch has potential denial of service",
             "url": "https://github.com/advisories/GHSA-g3hv-75wg-m249", "severity": "moderate"},
            {"source": 2, "name": "minimatch", "title": "minimatch.escape() output matches more or less",
             "url": "https://github.com/advisories/GHSA-c859-jr93-m5j4", "severity": "moderate"}]},
        "typedoc": {"name": "typedoc", "severity": "moderate", "isDirect": true, "via": ["minimatch"]}
    }, "metadata": {"vulnerabilities": {"total": 2}}}"#;

    fn advisory(id: &str) -> Advisory {
        Advisory {
            id: id.to_owned(),
            package: "minimatch".to_owned(),
            severity: "moderate".to_owned(),
            title: String::new(),
        }
    }

    fn allowed(id: &str, folder: &str) -> Allowed {
        Allowed {
            advisory: id.to_owned(),
            folder: folder.to_owned(),
            reason: "a reason".to_owned(),
            until: "a condition".to_owned(),
        }
    }

    #[test]
    fn reads_each_advisory_once_with_its_package() {
        let found = advisories(REPORT).unwrap();
        let ids: Vec<_> = found
            .iter()
            .map(|a| (a.id.as_str(), a.package.as_str(), a.severity.as_str()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("GHSA-c859-jr93-m5j4", "minimatch", "moderate"),
                ("GHSA-g3hv-75wg-m249", "minimatch", "moderate")
            ]
        );
        assert_eq!(found[1].title, "minimatch has potential denial of service");
    }

    #[test]
    fn reads_a_clean_report_as_no_advisories() {
        assert_eq!(
            advisories(r#"{"auditReportVersion": 2, "vulnerabilities": {}}"#).unwrap(),
            vec![]
        );
    }

    #[test]
    fn refuses_output_that_is_not_a_report() {
        assert!(matches!(advisories("npm ERR! network"), Err(AuditError::Report(_))));
    }

    #[test]
    fn reads_the_folders_and_the_allowed_advisories() {
        let text = "folders = [\"web\", \"layout\"]\n\n[[allow]]\nadvisory = \"GHSA-1\"\nfolder = \"layout\"\nreason = \"r\"\nuntil = \"u\"\n";
        let read = policy(text).unwrap();
        assert_eq!(read.folders, vec!["web", "layout"]);
        assert_eq!(read.allow[0].advisory, "GHSA-1");
        assert!(matches!(policy("folders = ["), Err(AuditError::Policy(_))));
    }

    #[test]
    fn reports_an_advisory_that_is_not_allowed() {
        let policy = Policy {
            folders: vec!["web".to_owned()],
            allow: vec![],
        };
        assert_eq!(
            problems("web", &[advisory("GHSA-1")], &policy),
            vec![Problem::Reported {
                folder: "web".to_owned(),
                advisory: advisory("GHSA-1")
            }]
        );
    }

    #[test]
    fn allows_an_advisory_only_in_its_own_folder() {
        let policy = Policy {
            folders: vec![],
            allow: vec![allowed("GHSA-1", "layout")],
        };
        assert_eq!(problems("layout", &[advisory("GHSA-1")], &policy), vec![]);
        assert_eq!(problems("web", &[advisory("GHSA-1")], &policy).len(), 1);
    }

    #[test]
    fn reports_an_exception_that_is_no_longer_needed() {
        let policy = Policy {
            folders: vec![],
            allow: vec![allowed("GHSA-1", "layout"), allowed("GHSA-2", "web")],
        };
        assert_eq!(
            problems("layout", &[], &policy),
            vec![Problem::NoLongerReported {
                folder: "layout".to_owned(),
                advisory: "GHSA-1".to_owned()
            }]
        );
    }

    #[test]
    fn says_what_is_wrong() {
        let mut reported = advisory("GHSA-1");
        reported.title = "a hole".to_owned();
        assert_eq!(
            Problem::Reported {
                folder: "web".to_owned(),
                advisory: reported
            }
            .to_string(),
            "web: GHSA-1 in minimatch (moderate): a hole; fix it, or allow it with a reason in npm-audit.toml"
        );
        assert_eq!(
            Problem::NoLongerReported {
                folder: "web".to_owned(),
                advisory: "GHSA-1".to_owned()
            }
            .to_string(),
            "web: GHSA-1 is allowed in npm-audit.toml but no longer reported; remove the exception"
        );
        assert!(
            advisories("x")
                .unwrap_err()
                .to_string()
                .starts_with("cannot read the output of npm audit: ")
        );
        assert!(
            policy("x")
                .unwrap_err()
                .to_string()
                .starts_with("cannot read npm-audit.toml: ")
        );
    }
}

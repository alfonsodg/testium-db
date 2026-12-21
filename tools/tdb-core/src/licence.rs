//! The licence gate.
//!
//! Two independent checks:
//!
//! 1. **Licence allowlist.** The licence declared by the provenance of a rule
//!    has to be one of the permissive licences the database may redistribute.
//!    Everything else — the SonarQube analyzer licence, the Semgrep Rules
//!    License, AGPL, GPL, proprietary and unknown licences — is rejected.
//! 2. **Rejected-source markers.** The whole text of a rule and of its fixtures
//!    is scanned for markers of a rejected source, so a rule that copied text
//!    fails even when its own licence field looks acceptable.

use std::fmt;
use std::path::Path;

use regex::{Regex, RegexBuilder};

use crate::error::Error;

/// Licences a rule of this database may be published under.
pub const ALLOWED: [&str; 6] = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "CC0-1.0",
];

/// Licences that are refused on purpose, with the reason shown to the author.
/// The list only improves the message: anything outside [`ALLOWED`] is refused.
const REJECTED: &[(&str, &str)] = &[
    (
        "ssalv1",
        "the SonarQube analyzer licence (SSALv1) is not redistributable",
    ),
    (
        "ssal-1.0",
        "the SonarQube analyzer licence (SSALv1) is not redistributable",
    ),
    (
        "sonarsource analyzer license v1.0",
        "the SonarQube analyzer licence (SSALv1) is not redistributable",
    ),
    (
        "sonarqube analyzer license",
        "the SonarQube analyzer licence (SSALv1) is not redistributable",
    ),
    (
        "semgrep rules license v1.0",
        "the Semgrep Rules License v1.0 is not redistributable",
    ),
    (
        "semgrep rules license",
        "the Semgrep Rules License v1.0 is not redistributable",
    ),
    (
        "semgrep-rules-license-1.0",
        "the Semgrep Rules License v1.0 is not redistributable",
    ),
    ("agpl", "AGPL is a copyleft licence and is not allowed"),
    ("agpl-1.0", "AGPL is a copyleft licence and is not allowed"),
    ("agpl-3.0", "AGPL is a copyleft licence and is not allowed"),
    (
        "agpl-3.0-only",
        "AGPL is a copyleft licence and is not allowed",
    ),
    (
        "agpl-3.0-or-later",
        "AGPL is a copyleft licence and is not allowed",
    ),
    ("gpl", "GPL is a copyleft licence and is not allowed"),
    ("gpl-1.0", "GPL is a copyleft licence and is not allowed"),
    ("gpl-2.0", "GPL is a copyleft licence and is not allowed"),
    (
        "gpl-2.0-only",
        "GPL is a copyleft licence and is not allowed",
    ),
    (
        "gpl-2.0-or-later",
        "GPL is a copyleft licence and is not allowed",
    ),
    ("gpl-3.0", "GPL is a copyleft licence and is not allowed"),
    (
        "gpl-3.0-only",
        "GPL is a copyleft licence and is not allowed",
    ),
    (
        "gpl-3.0-or-later",
        "GPL is a copyleft licence and is not allowed",
    ),
    ("proprietary", "proprietary licences are rejected"),
    ("commercial", "proprietary licences are rejected"),
    ("unlicensed", "an unlicensed rule cannot be redistributed"),
    ("none", "a rule without a licence cannot be redistributed"),
    ("unknown", "unknown licences are rejected"),
];

/// Why a licence is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenceProblem {
    /// The licence is refused on purpose.
    Rejected {
        /// What the rule declared.
        licence: String,
        /// Why it is refused.
        reason: String,
    },
    /// The licence is not in the allowlist and is not a known rejection.
    Unknown {
        /// What the rule declared.
        licence: String,
    },
}

impl fmt::Display for LicenceProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected { licence, reason } => {
                write!(formatter, "the licence `{licence}` is rejected: {reason}")
            }
            Self::Unknown { licence } => write!(
                formatter,
                "the licence `{licence}` is not in the allowlist ({}) and unknown licences are rejected",
                ALLOWED.join(", ")
            ),
        }
    }
}

/// One marker of a rejected source.
#[derive(Debug, Clone)]
pub struct Marker {
    /// The line of the policy file, shown to the author of the rule.
    pub label: String,
    /// Compiled matcher.
    regex: Regex,
}

impl Marker {
    /// Whether the marker appears in the text.
    pub fn matches(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

/// The licence policy: the allowlist plus the markers of rejected sources.
#[derive(Debug, Clone)]
pub struct Policy {
    markers: Vec<Marker>,
}

impl Policy {
    /// Marker list shipped with the tool; the repository file is the source of
    /// truth and this constant is that file at compile time.
    pub const MARKERS: &'static str = include_str!("../../../policy/rejected-source-markers.txt");

    /// The policy of the repository.
    pub fn embedded() -> Result<Self, Error> {
        Self::from_text(Self::MARKERS)
    }

    /// Build a policy from the text of a marker file.
    pub fn from_text(text: &str) -> Result<Self, Error> {
        let mut markers = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let regex = match line.strip_prefix("re:") {
                Some(pattern) => Regex::new(pattern.trim()),
                None => RegexBuilder::new(&regex::escape(line))
                    .case_insensitive(true)
                    .build(),
            }
            .map_err(|error| Error::Policy {
                path: format!("marker line {}", index + 1),
                message: error.to_string(),
            })?;
            markers.push(Marker {
                label: line.to_string(),
                regex,
            });
        }
        Ok(Self { markers })
    }

    /// Build a policy from a marker file.
    pub fn from_file(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| Error::read(path.display().to_string(), error))?;
        Self::from_text(&text)
    }

    /// Check a declared licence against the allowlist.
    ///
    /// Allowlisted identifiers are matched exactly, as SPDX writes them;
    /// rejections are matched without regard to case, so `ssalv1` and `SSALv1`
    /// are refused the same way.
    pub fn check_licence(&self, licence: &str) -> Result<(), LicenceProblem> {
        let declared = licence.trim();
        if ALLOWED.contains(&declared) {
            return Ok(());
        }
        let lowered = declared.to_ascii_lowercase();
        if let Some((_, reason)) = REJECTED.iter().find(|(name, _)| *name == lowered) {
            return Err(LicenceProblem::Rejected {
                licence: declared.to_string(),
                reason: (*reason).to_string(),
            });
        }
        Err(LicenceProblem::Unknown {
            licence: declared.to_string(),
        })
    }

    /// Markers of rejected sources found in a text, sorted and unique.
    pub fn scan(&self, text: &str) -> Vec<String> {
        let mut found: Vec<String> = self
            .markers
            .iter()
            .filter(|marker| marker.matches(text))
            .map(|marker| marker.label.clone())
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// Markers of the policy, for documentation and tests.
    pub fn markers(&self) -> &[Marker] {
        &self.markers
    }
}

#[cfg(test)]
mod tests {
    use super::{ALLOWED, LicenceProblem, Policy};

    fn policy() -> Policy {
        Policy::embedded().expect("the embedded policy must parse")
    }

    #[test]
    fn accepts_every_allowlisted_licence() {
        for licence in ALLOWED {
            assert_eq!(policy().check_licence(licence), Ok(()));
        }
    }

    #[test]
    fn rejects_the_sonarqube_analyzer_licence() {
        let problem = policy().check_licence("SSALv1").unwrap_err();

        assert!(matches!(problem, LicenceProblem::Rejected { .. }));
        assert!(problem.to_string().contains("SonarQube"));
    }

    #[test]
    fn rejects_the_semgrep_rules_licence() {
        let problem = policy()
            .check_licence("Semgrep Rules License v1.0")
            .unwrap_err();

        assert!(problem.to_string().contains("Semgrep"));
    }

    #[test]
    fn rejects_copyleft_and_proprietary_licences() {
        for licence in ["AGPL-3.0", "GPL-3.0-only", "proprietary", "UNLICENSED"] {
            let problem = policy().check_licence(licence).unwrap_err();
            assert!(
                matches!(problem, LicenceProblem::Rejected { .. }),
                "{licence} must be rejected on purpose"
            );
        }
    }

    #[test]
    fn rejects_an_unknown_licence() {
        let problem = policy().check_licence("Beerware").unwrap_err();

        assert!(matches!(problem, LicenceProblem::Unknown { .. }));
    }

    #[test]
    fn finds_a_marker_of_a_rejected_source() {
        let found = policy().scan("This rule was ported from the SonarQube analyzer.");

        assert_eq!(found, vec!["sonarqube".to_string()]);
    }

    #[test]
    fn finds_a_marker_case_insensitively() {
        let found = policy().scan("see SEMGREP for details");

        assert!(found.iter().any(|marker| marker == "semgrep"));
    }

    #[test]
    fn finds_a_rule_key_of_a_rejected_source() {
        let found = policy().scan("this is java:S1234 in disguise");

        assert!(!found.is_empty());
    }

    #[test]
    fn accepts_ordinary_rule_text() {
        let found = policy().scan("Handle the error instead of unwrapping the value.");

        assert!(found.is_empty(), "unexpected markers: {found:?}");
    }

    #[test]
    fn the_embedded_policy_is_the_repository_file() {
        assert!(Policy::MARKERS.contains("sonarqube"));
        assert!(!policy().markers().is_empty());
    }
}

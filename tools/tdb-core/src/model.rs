//! The rule and fixtures documents as they are written on disk.

use std::collections::HashMap;

use ast_grep_config::{SerializableRule, SerializableRuleCore, Transformation};
use ast_grep_language::SupportLang;
use serde::{Deserialize, Serialize};

/// Language a rule applies to.
///
/// The identifier used in a rule file is the lowercase name; the directory that
/// holds the rule is one of the languages the rule declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Rust sources.
    Rust,
    /// Python sources.
    Python,
    /// JavaScript sources.
    JavaScript,
    /// TypeScript sources, `.ts` and `.tsx`.
    TypeScript,
}

impl Language {
    /// Every language the catalogue supports.
    pub const ALL: [Language; 4] = [
        Language::Rust,
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
    ];

    /// Identifier used in rule and fixtures files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
        }
    }

    /// Language of a directory name, when it names one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.name() == name)
    }

    /// ast-grep grammar that parses a file of this language.
    ///
    /// TypeScript has two grammars: JSX needs the `.tsx` one, and a `.ts` file
    /// parsed with it would report errors, so the path decides.
    pub fn support(self, path: &str) -> SupportLang {
        match self {
            Self::Rust => SupportLang::Rust,
            Self::Python => SupportLang::Python,
            Self::JavaScript => SupportLang::JavaScript,
            Self::TypeScript => {
                if path.to_ascii_lowercase().ends_with(".tsx") {
                    SupportLang::Tsx
                } else {
                    SupportLang::TypeScript
                }
            }
        }
    }

    /// Path a snippet is pretended to come from when a fixture does not name one.
    pub const fn default_path(self) -> &'static str {
        match self {
            Self::Rust => "fixture.rs",
            Self::Python => "fixture.py",
            Self::JavaScript => "fixture.js",
            Self::TypeScript => "fixture.ts",
        }
    }
}

/// How bad a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Blocks the build.
    Blocker,
    /// Must be fixed before release.
    Critical,
    /// Should be fixed.
    Major,
    /// Worth fixing.
    Minor,
    /// Informative.
    Info,
}

impl Severity {
    /// Identifier used in rule files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Blocker => "blocker",
            Self::Critical => "critical",
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Info => "info",
        }
    }
}

/// Which property of the code a rule protects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// Confidentiality, integrity, availability.
    Security,
    /// Correctness.
    Reliability,
    /// Readability and changeability.
    Maintainability,
    /// Speed and resource use.
    Performance,
}

impl Quality {
    /// Identifier used in rule files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::Reliability => "reliability",
            Self::Maintainability => "maintainability",
            Self::Performance => "performance",
        }
    }
}

/// Lifecycle status of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Usable in production analyses.
    Ready,
    /// Usable, still under observation.
    Beta,
    /// Kept for compatibility, not recommended.
    Deprecated,
}

impl Status {
    /// Identifier used in rule files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Beta => "beta",
            Self::Deprecated => "deprecated",
        }
    }
}

/// Per-path override of a rule.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    /// Gitignore-style patterns the override applies to.
    pub paths: Vec<String>,
    /// Whether the rule runs on those paths.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Severity the rule reports on those paths.
    #[serde(default)]
    pub severity: Option<Severity>,
}

/// CWE and OWASP Top 10 mapping of a rule.
///
/// The shape of the mapping — the identifiers of a CWE, the categories of the
/// OWASP Top 10 and the absence of duplicates — is enforced by
/// `schema/rule.schema.json`. The validator demands the block of a security
/// rule; see [`crate::validate`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Standards {
    /// CWE identifiers, such as `CWE-78`.
    #[serde(default)]
    pub cwe: Vec<String>,
    /// Categories of the OWASP Top 10 2021 edition, such as `A03`.
    #[serde(default, rename = "owasp-2021")]
    pub owasp_2021: Vec<String>,
    /// Categories of the OWASP Top 10 2025 edition, such as `A05`.
    #[serde(default, rename = "owasp-2025")]
    pub owasp_2025: Vec<String>,
}

/// Where a rule comes from and under which licence it is published.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    /// Reference the rule comes from or is inspired by.
    pub source: String,
    /// Name or handle of the author of this text.
    pub author: String,
    /// SPDX identifier of the rule text itself.
    pub licence: String,
    /// `true` when the text was written for this database.
    pub original: bool,
    /// SPDX identifier of the source, required when the rule derives from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_licence: Option<String>,
    /// What changed with respect to the source, required when it derives from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// One rule file, exactly as written. Unknown fields are rejected.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    /// Stable identifier, also the file name.
    pub id: String,
    /// One short line naming the problem.
    pub title: String,
    /// What the reader of a finding is told.
    pub message: String,
    /// Longer explanation, optional.
    #[serde(default)]
    pub description: Option<String>,
    /// How bad a finding is.
    pub severity: Severity,
    /// Which property of the code the rule protects.
    pub quality: Quality,
    /// Languages the rule applies to; the first one is its primary language.
    pub languages: Vec<Language>,
    /// Free tags such as `cwe-755`.
    pub tags: Vec<String>,
    /// Remediation effort, a whole number followed by `m`, `h` or `d`.
    pub effort: String,
    /// Lifecycle status.
    pub status: Status,
    /// Measured precision, empty until the precision programme fills it.
    pub precision: String,
    /// CWE and OWASP Top 10 mapping; required of every security rule.
    #[serde(default)]
    pub standards: Option<Standards>,
    /// ast-grep rule core.
    pub rule: SerializableRule,
    /// Metavariable constraints of the core.
    #[serde(default)]
    pub constraints: Option<HashMap<String, SerializableRule>>,
    /// Reusable sub-rules of the core.
    #[serde(default)]
    pub utils: Option<HashMap<String, SerializableRule>>,
    /// Metavariable transformations of the core.
    #[serde(default)]
    pub transform: Option<HashMap<String, Transformation>>,
    /// Per-path overrides.
    #[serde(default)]
    pub overrides: Vec<Override>,
    /// Where the rule comes from and under which licence.
    pub provenance: Provenance,
}

/// Metadata of a rule, without its ast-grep core.
///
/// The core is kept apart because it is compiled by the fixture runner and
/// cannot be cloned, while the metadata is read by the validator, the pack
/// builder and the documentation generator.
#[derive(Debug, Clone)]
pub struct RuleMeta {
    /// Stable identifier, also the file name.
    pub id: String,
    /// One short line naming the problem.
    pub title: String,
    /// What the reader of a finding is told.
    pub message: String,
    /// Longer explanation, optional.
    pub description: Option<String>,
    /// How bad a finding is.
    pub severity: Severity,
    /// Which property of the code the rule protects.
    pub quality: Quality,
    /// Languages the rule applies to; the first one is its primary language.
    pub languages: Vec<Language>,
    /// Free tags such as `cwe-755`.
    pub tags: Vec<String>,
    /// Remediation effort.
    pub effort: String,
    /// Lifecycle status.
    pub status: Status,
    /// Measured precision, empty until the precision programme fills it.
    pub precision: String,
    /// CWE and OWASP Top 10 mapping; required of every security rule.
    pub standards: Option<Standards>,
    /// Per-path overrides.
    pub overrides: Vec<Override>,
    /// Where the rule comes from and under which licence.
    pub provenance: Provenance,
}

impl RuleFile {
    /// Split a parsed rule file into its metadata and its compilable core.
    pub fn into_parts(self) -> (RuleMeta, SerializableRuleCore) {
        let core = SerializableRuleCore {
            rule: self.rule,
            constraints: self.constraints,
            utils: self.utils,
            transform: self.transform,
        };
        let meta = RuleMeta {
            id: self.id,
            title: self.title,
            message: self.message,
            description: self.description,
            severity: self.severity,
            quality: self.quality,
            languages: self.languages,
            tags: self.tags,
            effort: self.effort,
            status: self.status,
            precision: self.precision,
            standards: self.standards,
            overrides: self.overrides,
            provenance: self.provenance,
        };
        (meta, core)
    }
}

/// One case of a fixtures file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureCase {
    /// Short name of the case, unique inside the file.
    pub name: String,
    /// Language of the snippet; the primary language of the rule when absent.
    #[serde(default)]
    pub language: Option<Language>,
    /// Path the snippet is pretended to come from; selects the grammar variant.
    #[serde(default)]
    pub path: Option<String>,
    /// The snippet itself.
    pub code: String,
}

/// The fixtures of one rule: cases it must match and cases it must not match.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixturesFile {
    /// Identifier of the rule these fixtures belong to.
    pub rule: String,
    /// Sources the rule must match at least once.
    pub positive: Vec<FixtureCase>,
    /// Sources the rule must not match at all.
    pub negative: Vec<FixtureCase>,
}

/// Detached-signature information published in the manifest.
///
/// The block names the minisign signature of the pack's checksum file and the
/// public key that verifies it. It carries no timestamp, so a signed manifest
/// is still deterministic.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestSignature {
    /// Signature algorithm; currently always `minisign`.
    pub algorithm: String,
    /// Minisign key fingerprint, from the public key comment line.
    pub key_fingerprint: String,
    /// Minisign public key, base64, from the second line of the public key file.
    pub public_key: String,
    /// Checksum file the signature covers, for example
    /// `testium-db-0.2.1.tar.gz.sha256`.
    pub signed_file: String,
    /// Detached signature of that file, `<signed_file>.minisig`.
    pub signature_file: String,
}

/// Metadata of a pack, read from `catalogue.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackMeta {
    /// Name of the pack.
    pub pack: String,
    /// Immutable semantic version of the pack.
    pub version: String,
    /// Version of the rule schema the rules are written against.
    pub target_schema_version: String,
}

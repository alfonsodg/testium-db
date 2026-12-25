//! Tools of the `testium-db` catalogue: validator, fixture runner, licence
//! gate, pack builder and documentation generator.
//!
//! The crate reads the catalogue of a repository and produces the artifacts the
//! specification describes. It never analyses a repository: the engine that
//! evaluates these rules lives in testium.

pub mod catalogue;
pub mod docs;
pub mod error;
pub mod fixtures;
pub mod hash;
pub mod licence;
pub mod model;
pub mod pack;
pub mod schema;
pub mod validate;

use std::path::{Path, PathBuf};

pub use catalogue::{Catalogue, FixturesEntry, RuleEntry};
pub use error::{Error, Violation};
pub use fixtures::{CaseKind, CaseResult, run_catalogue, run_rule};
pub use licence::{LicenceProblem, Policy};
pub use model::{
    FixtureCase, FixturesFile, Language, Override, PackMeta, Provenance, Quality, RuleFile,
    RuleMeta, Severity, Standards, Status,
};
pub use schema::{Schema, SchemaError, SchemaViolation};

/// The three schemas of the repository.
#[derive(Debug, Clone)]
pub struct Schemas {
    /// Format of a rule file.
    pub rule: Schema,
    /// Format of a fixtures file.
    pub fixtures: Schema,
    /// Format of the manifest of a pack.
    pub manifest: Schema,
}

impl Schemas {
    /// Rule schema shipped with the tool.
    pub const RULE: &'static str = include_str!("../../../schema/rule.schema.json");
    /// Fixtures schema shipped with the tool.
    pub const FIXTURES: &'static str = include_str!("../../../schema/fixtures.schema.json");
    /// Manifest schema shipped with the tool.
    pub const MANIFEST: &'static str = include_str!("../../../schema/manifest.schema.json");

    /// The schemas of the repository, compiled into the tool.
    pub fn embedded() -> Result<Self, Error> {
        Ok(Self {
            rule: parse_schema("schema/rule.schema.json", Self::RULE)?,
            fixtures: parse_schema("schema/fixtures.schema.json", Self::FIXTURES)?,
            manifest: parse_schema("schema/manifest.schema.json", Self::MANIFEST)?,
        })
    }

    /// The schemas read from a directory.
    pub fn from_dir(directory: &Path) -> Result<Self, Error> {
        Ok(Self {
            rule: read_schema(&directory.join("rule.schema.json"))?,
            fixtures: read_schema(&directory.join("fixtures.schema.json"))?,
            manifest: read_schema(&directory.join("manifest.schema.json"))?,
        })
    }
}

/// Parse one embedded schema.
fn parse_schema(name: &str, text: &str) -> Result<Schema, Error> {
    Schema::parse(text).map_err(|error| Error::Schema {
        path: name.to_string(),
        message: error.to_string(),
    })
}

/// Read one schema from disk.
fn read_schema(path: &Path) -> Result<Schema, Error> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| Error::read(path.display().to_string(), error))?;
    parse_schema(&path.display().to_string(), &text)
}

/// A checkout of the catalogue: where the rules, the schemas and the metadata
/// live.
#[derive(Debug, Clone)]
pub struct Project {
    /// Root of the repository.
    pub root: PathBuf,
    /// Directory that holds the rules.
    pub rules_dir: PathBuf,
}

impl Project {
    /// Project rooted at a directory, with its rules under `rules/`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let rules_dir = root.join("rules");
        Self { root, rules_dir }
    }

    /// Project with an explicit rules directory.
    pub fn with_rules_dir(root: impl Into<PathBuf>, rules_dir: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            rules_dir: rules_dir.into(),
        }
    }

    /// Read the catalogue.
    pub fn load(&self) -> Result<Catalogue, Error> {
        Catalogue::load(&self.root, &self.rules_dir)
    }

    /// The schemas of the repository.
    pub fn schemas(&self) -> Result<Schemas, Error> {
        Schemas::from_dir(&self.root.join("schema"))
    }

    /// The licence policy of the repository.
    pub fn policy(&self) -> Result<Policy, Error> {
        Policy::from_file(&self.root.join("policy/rejected-source-markers.txt"))
    }

    /// Metadata of the pack.
    pub fn meta(&self) -> Result<PackMeta, Error> {
        pack::read_meta(&self.root)
    }

    /// The changelog that travels inside the pack.
    pub fn changelog(&self) -> Result<String, Error> {
        pack::read_changelog(&self.root)
    }

    /// Documentation of the rules.
    pub fn render_docs(&self, catalogue: &Catalogue) -> Result<String, Error> {
        Ok(docs::render(catalogue, &self.meta()?))
    }
}

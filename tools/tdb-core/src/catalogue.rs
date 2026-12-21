//! Loading the catalogue.
//!
//! Loading reads every rule file and every fixtures file, parses them twice —
//! once as a generic document, so the JSON Schema can be applied, and once as
//! the typed rule — and pairs each rule with its fixtures.
//!
//! The checks that do not need to run a rule live in [`crate::validate`], and
//! running the fixtures is the job of [`crate::fixtures`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ast_grep_config::SerializableRuleCore;
use serde_json::Value;

use crate::error::{Error, Violation};
use crate::hash::sha256_hex;
use crate::model::{FixturesFile, RuleFile, RuleMeta};

/// A fixtures file with everything the tools need from it.
pub struct FixturesEntry {
    /// Path relative to the root of the repository, with `/` separators.
    pub rel_path: String,
    /// The text of the file.
    pub text: String,
    /// SHA-256 of the file.
    pub sha256: String,
    /// The document, for the JSON Schema.
    pub value: Option<Value>,
    /// The parsed fixtures.
    pub file: Option<FixturesFile>,
}

/// A rule file with everything the tools need from it.
pub struct RuleEntry {
    /// Path relative to the root of the repository, with `/` separators.
    pub rel_path: String,
    /// The text of the file.
    pub text: String,
    /// SHA-256 of the file.
    pub sha256: String,
    /// The document, for the JSON Schema.
    pub value: Option<Value>,
    /// Metadata of the rule.
    pub meta: Option<RuleMeta>,
    /// Compilable ast-grep core of the rule.
    pub core: Option<SerializableRuleCore>,
    /// Fixtures of the rule, when the file exists and parses.
    pub fixtures: Option<FixturesEntry>,
}

impl RuleEntry {
    /// Identifier of the rule, when the file parsed.
    pub fn id(&self) -> Option<&str> {
        self.meta.as_ref().map(|meta| meta.id.as_str())
    }

    /// Whether the rule can be compiled and run.
    pub fn is_usable(&self) -> bool {
        self.meta.is_some() && self.core.is_some() && self.fixtures.is_some()
    }
}

/// The rules of a repository, sorted by path.
pub struct Catalogue {
    /// Directory the rules were read from.
    pub rules_dir: PathBuf,
    /// Rules, sorted by relative path.
    pub rules: Vec<RuleEntry>,
    /// Problems found while reading the files.
    pub load_violations: Vec<Violation>,
}

impl Catalogue {
    /// Read every rule and fixtures file under `rules_dir`.
    ///
    /// Paths are reported relative to `root` when `rules_dir` lives inside it,
    /// so a pack keeps the `rules/<language>/<id>.yml` shape.
    pub fn load(root: &Path, rules_dir: &Path) -> Result<Self, Error> {
        let mut paths = Vec::new();
        collect_files(rules_dir, &mut paths)?;
        paths.sort();

        let prefix = rules_dir.strip_prefix(root).unwrap_or(Path::new(""));
        let mut rules: BTreeMap<String, RuleEntry> = BTreeMap::new();
        let mut fixtures: BTreeMap<String, FixturesEntry> = BTreeMap::new();
        let mut violations = Vec::new();

        for path in paths {
            let relative = path.strip_prefix(rules_dir).unwrap_or(&path);
            let rel_path = to_slash(&prefix.join(relative));
            let text = std::fs::read_to_string(&path)
                .map_err(|error| Error::read(path.display().to_string(), error))?;
            let sha256 = sha256_hex(text.as_bytes());

            if is_fixtures_path(&rel_path) {
                let (value, file) = parse_fixtures(&text);
                if value.is_none() {
                    violations.push(Violation::new(
                        "fixtures.parse",
                        &rel_path,
                        "the file is not a YAML document the tools can read",
                    ));
                }
                if file.is_none() {
                    violations.push(Violation::new(
                        "fixtures.parse",
                        &rel_path,
                        "the file does not follow the fixtures format; see schema/fixtures.schema.json",
                    ));
                }
                fixtures.insert(
                    rel_path.clone(),
                    FixturesEntry {
                        rel_path,
                        text,
                        sha256,
                        value,
                        file,
                    },
                );
            } else {
                let (value, meta, core) = parse_rule(&text);
                if value.is_none() {
                    violations.push(Violation::new(
                        "rule.parse",
                        &rel_path,
                        "the file is not a YAML document the tools can read",
                    ));
                }
                if meta.is_none() {
                    violations.push(Violation::new(
                        "rule.parse",
                        &rel_path,
                        "the file does not follow the rule format; see schema/rule.schema.json",
                    ));
                }
                rules.insert(
                    rel_path.clone(),
                    RuleEntry {
                        rel_path,
                        text,
                        sha256,
                        value,
                        meta,
                        core,
                        fixtures: None,
                    },
                );
            }
        }

        let mut entries: Vec<RuleEntry> = Vec::with_capacity(rules.len());
        for (rel_path, mut rule) in rules {
            let expected = fixtures_path_of(&rel_path);
            match fixtures.remove(&expected) {
                Some(found) => rule.fixtures = Some(found),
                None => violations.push(Violation::new(
                    "fixtures.missing",
                    &rel_path,
                    format!("the fixtures file `{expected}` is missing; every rule needs one"),
                )),
            }
            entries.push(rule);
        }
        for (rel_path, _) in fixtures {
            violations.push(Violation::new(
                "fixtures.orphan",
                &rel_path,
                "this fixtures file has no rule next to it",
            ));
        }

        Ok(Self {
            rules_dir: rules_dir.to_path_buf(),
            rules: entries,
            load_violations: violations,
        })
    }

    /// Rules that can be compiled and run.
    pub fn usable(&self) -> impl Iterator<Item = &RuleEntry> {
        self.rules.iter().filter(|rule| rule.is_usable())
    }

    /// Hash of the catalogue content: one line per rule file, sorted by path.
    ///
    /// The line is `<path>\n<sha256 of the rule>\n<sha256 of the fixtures>\n`,
    /// with `-` when the fixtures file is missing. A consumer puts this value in
    /// its analysis cache key.
    pub fn catalogue_version(&self) -> String {
        let mut buffer = String::new();
        for rule in &self.rules {
            buffer.push_str(&rule.rel_path);
            buffer.push('\n');
            buffer.push_str(&rule.sha256);
            buffer.push('\n');
            buffer.push_str(
                rule.fixtures
                    .as_ref()
                    .map(|fixtures| fixtures.sha256.as_str())
                    .unwrap_or("-"),
            );
            buffer.push('\n');
        }
        sha256_hex(buffer.as_bytes())
    }
}

/// Parse a rule file into its document and its typed parts.
fn parse_rule(
    text: &str,
) -> (
    Option<Value>,
    Option<RuleMeta>,
    Option<SerializableRuleCore>,
) {
    let value = ast_grep_config::from_str::<Value>(text).ok();
    match ast_grep_config::from_str::<RuleFile>(text) {
        Ok(file) => {
            let (meta, core) = file.into_parts();
            (value, Some(meta), Some(core))
        }
        Err(_) => (value, None, None),
    }
}

/// Parse a fixtures file into its document and its typed form.
fn parse_fixtures(text: &str) -> (Option<Value>, Option<FixturesFile>) {
    let value = ast_grep_config::from_str::<Value>(text).ok();
    let file = ast_grep_config::from_str::<FixturesFile>(text).ok();
    (value, file)
}

/// Collect every YAML file under a directory, recursively.
fn collect_files(directory: &Path, out: &mut Vec<PathBuf>) -> Result<(), Error> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| Error::read(directory.display().to_string(), error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::read(directory.display().to_string(), error))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("yml" | "yaml")
        ) {
            out.push(path);
        }
    }
    Ok(())
}

/// Whether a path names a fixtures file.
fn is_fixtures_path(rel_path: &str) -> bool {
    file_name(rel_path).contains(".fixtures.")
}

/// Path of the fixtures file that belongs to a rule file.
fn fixtures_path_of(rel_path: &str) -> String {
    let name = file_name(rel_path);
    let extension = name.rsplit('.').next().unwrap_or("yml");
    let stem = name.trim_end_matches(&format!(".{extension}"));
    let parent = rel_path.trim_end_matches(&name);
    format!("{parent}{stem}.fixtures.{extension}")
}

/// File name of a path with `/` separators.
pub(crate) fn file_name(rel_path: &str) -> &str {
    rel_path.rsplit('/').next().unwrap_or(rel_path)
}

/// File name without its extension.
pub(crate) fn file_stem(rel_path: &str) -> &str {
    let name = file_name(rel_path);
    match name.rfind('.') {
        Some(index) => &name[..index],
        None => name,
    }
}

/// Name of the directory that holds a path.
pub(crate) fn parent_name(rel_path: &str) -> String {
    let mut parts: Vec<&str> = rel_path.split('/').collect();
    parts.pop();
    parts.pop().unwrap_or("").to_string()
}

/// Render a path with `/` separators.
pub(crate) fn to_slash(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::{file_stem, fixtures_path_of, is_fixtures_path, parent_name, to_slash};
    use std::path::Path;

    #[test]
    fn recognises_a_fixtures_path() {
        assert!(is_fixtures_path("rules/python/x.fixtures.yml"));
        assert!(!is_fixtures_path("rules/python/x.yml"));
    }

    #[test]
    fn builds_the_fixtures_path_of_a_rule() {
        assert_eq!(
            fixtures_path_of("rules/python/x.yml"),
            "rules/python/x.fixtures.yml"
        );
        assert_eq!(
            fixtures_path_of("rules/rust/a.b.yml"),
            "rules/rust/a.b.fixtures.yml"
        );
    }

    #[test]
    fn reads_the_stem_and_the_directory() {
        assert_eq!(
            file_stem("rules/python/no-bare-except.yml"),
            "no-bare-except"
        );
        assert_eq!(parent_name("rules/python/no-bare-except.yml"), "python");
    }

    #[test]
    fn renders_paths_with_slashes() {
        assert_eq!(to_slash(Path::new("rules/python")), "rules/python");
    }
}

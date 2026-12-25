//! Checks that do not need to run a rule.
//!
//! The format of a rule and of its fixtures, the identity of a rule (file
//! name, directory, uniqueness), the compilation of the rule core for every
//! language it declares, the provenance and licence gate, and the fixtures
//! file itself. Running the fixtures is the job of [`crate::fixtures`].

use std::collections::BTreeMap;

use ast_grep_config::DeserializeEnv;

use crate::catalogue::{Catalogue, FixturesEntry, RuleEntry, file_stem, parent_name};
use crate::error::Violation;
use crate::licence::{LicenceProblem, Policy};
use crate::model::{Language, Quality, RuleMeta};
use crate::schema::Schema;

impl Catalogue {
    /// Everything that can be checked without running a rule.
    pub fn validate(
        &self,
        rule_schema: &Schema,
        fixtures_schema: &Schema,
        policy: &Policy,
    ) -> Vec<Violation> {
        let mut out = self.load_violations.clone();

        let mut ids: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for rule in &self.rules {
            if let Some(id) = rule.id() {
                ids.entry(id).or_default().push(rule.rel_path.as_str());
            }
        }
        for (id, paths) in &ids {
            if paths.len() > 1 {
                for path in paths {
                    out.push(Violation::new(
                        "rule.duplicate_id",
                        *path,
                        format!(
                            "the identifier `{id}` is used by {} files; identifiers are unique",
                            paths.len()
                        ),
                    ));
                }
            }
        }

        for rule in &self.rules {
            validate_rule(rule, rule_schema, fixtures_schema, policy, &mut out);
        }

        out.sort();
        out
    }
}

/// Check one rule and its fixtures.
fn validate_rule(
    rule: &RuleEntry,
    rule_schema: &Schema,
    fixtures_schema: &Schema,
    policy: &Policy,
    out: &mut Vec<Violation>,
) {
    if let Some(value) = &rule.value {
        for violation in rule_schema.validate(value) {
            out.push(Violation::new(
                "schema.rule",
                &rule.rel_path,
                violation.to_string(),
            ));
        }
    }
    for marker in policy.scan(&rule.text) {
        out.push(Violation::new(
            "licence.marker",
            &rule.rel_path,
            format!(
                "the text matches the rejected-source marker `{marker}`; a rule must not copy or reference a rejected source"
            ),
        ));
    }

    let Some(meta) = &rule.meta else {
        return;
    };

    let stem = file_stem(&rule.rel_path);
    if stem != meta.id {
        out.push(Violation::new(
            "rule.id_mismatch",
            &rule.rel_path,
            format!(
                "the file is named `{stem}` but the rule declares the identifier `{}`",
                meta.id
            ),
        ));
    }

    let directory = parent_name(&rule.rel_path);
    match Language::from_name(&directory) {
        None => out.push(Violation::new(
            "rule.language_dir",
            &rule.rel_path,
            format!("`{directory}` is not a language directory; rules live in `rules/<language>/`"),
        )),
        Some(language) if !meta.languages.contains(&language) => out.push(Violation::new(
            "rule.language_dir",
            &rule.rel_path,
            format!("the rule is stored under `{directory}` but does not declare that language"),
        )),
        Some(_) => {}
    }

    if let Some(core) = &rule.core {
        for language in &meta.languages {
            let support = language.support(language.default_path());
            if let Err(error) = core.get_matcher(DeserializeEnv::new(support)) {
                out.push(Violation::new(
                    "rule.core",
                    &rule.rel_path,
                    format!(
                        "the rule core does not compile for `{}`: {error}",
                        language.name()
                    ),
                ));
            }
        }
    }

    if let Err(problem) = policy.check_licence(&meta.provenance.licence) {
        let code = match problem {
            LicenceProblem::Rejected { .. } => "licence.rejected",
            LicenceProblem::Unknown { .. } => "licence.unknown",
        };
        out.push(Violation::new(code, &rule.rel_path, problem.to_string()));
    }

    if is_security(meta) && !meta.tags.iter().any(|tag| is_cwe_tag(tag)) {
        out.push(Violation::new(
            "rule.security_cwe",
            &rule.rel_path,
            "a security rule must carry at least one `cwe-<number>` tag",
        ));
    }

    check_standards(meta, &rule.rel_path, out);

    if !meta.provenance.original {
        match &meta.provenance.source_licence {
            None => out.push(Violation::new(
                "provenance.source_licence",
                &rule.rel_path,
                "a rule that derives from another source must declare `provenance.source_licence`",
            )),
            Some(source_licence) => {
                if let Err(problem) = policy.check_licence(source_licence) {
                    out.push(Violation::new(
                        "provenance.source_licence",
                        &rule.rel_path,
                        format!("the source of the rule cannot be used: {problem}"),
                    ));
                }
            }
        }
        if meta.provenance.notes.is_none() {
            out.push(Violation::new(
                "provenance.notes",
                &rule.rel_path,
                "a rule that derives from another source must say in `provenance.notes` what changed",
            ));
        }
    }

    if let Some(fixtures) = &rule.fixtures {
        validate_fixtures(meta, fixtures, fixtures_schema, policy, out);
    }
}

/// Check the fixtures file of one rule.
fn validate_fixtures(
    meta: &RuleMeta,
    fixtures: &FixturesEntry,
    fixtures_schema: &Schema,
    policy: &Policy,
    out: &mut Vec<Violation>,
) {
    if let Some(value) = &fixtures.value {
        for violation in fixtures_schema.validate(value) {
            out.push(Violation::new(
                "schema.fixtures",
                &fixtures.rel_path,
                violation.to_string(),
            ));
        }
    }
    for marker in policy.scan(&fixtures.text) {
        out.push(Violation::new(
            "licence.marker",
            &fixtures.rel_path,
            format!(
                "the text matches the rejected-source marker `{marker}`; fixtures must not copy a rejected source"
            ),
        ));
    }

    let Some(file) = &fixtures.file else {
        return;
    };

    if file.rule != meta.id {
        out.push(Violation::new(
            "fixtures.rule_mismatch",
            &fixtures.rel_path,
            format!(
                "the fixtures declare the rule `{}` but belong to `{}`",
                file.rule, meta.id
            ),
        ));
    }

    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for case in file.positive.iter().chain(file.negative.iter()) {
        *names.entry(case.name.as_str()).or_default() += 1;
        if let Some(language) = case.language
            && !meta.languages.contains(&language)
        {
            out.push(Violation::new(
                "fixtures.language",
                &fixtures.rel_path,
                format!(
                    "the case `{}` is written in `{}`, which the rule does not declare",
                    case.name,
                    language.name()
                ),
            ));
        }
    }
    for (name, count) in names {
        if count > 1 {
            out.push(Violation::new(
                "fixtures.duplicate_case",
                &fixtures.rel_path,
                format!("the case name `{name}` is used {count} times"),
            ));
        }
    }
}

/// Whether a rule is a security rule: its quality is security, or it carries
/// the `security` tag.
fn is_security(meta: &RuleMeta) -> bool {
    meta.quality == Quality::Security
        || meta
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("security"))
}

/// Check the standards of a rule.
///
/// The schema checks the shape of the block — CWE identifiers, OWASP categories
/// and no duplicates. What it cannot express is that a security rule needs one:
/// at least a CWE identifier and an OWASP Top 10 category of either edition.
fn check_standards(meta: &RuleMeta, path: &str, out: &mut Vec<Violation>) {
    if !is_security(meta) {
        return;
    }
    let Some(standards) = &meta.standards else {
        out.push(Violation::new(
            "rule.standards_missing",
            path,
            "a security rule declares no `standards`; add a CWE identifier and an OWASP Top 10 \
             category, such as `standards` with `cwe: [CWE-78]`, `owasp-2021: [A03]` and \
             `owasp-2025: [A05]`",
        ));
        return;
    };
    if standards.cwe.is_empty() {
        out.push(Violation::new(
            "rule.standards_cwe",
            path,
            "a security rule declares no CWE identifier (`standards.cwe`); add at least one, \
             such as `CWE-78`",
        ));
    }
    if standards.owasp_2021.is_empty() && standards.owasp_2025.is_empty() {
        out.push(Violation::new(
            "rule.standards_owasp",
            path,
            "a security rule declares no OWASP Top 10 category (`standards.owasp-2021` or \
             `standards.owasp-2025`); add at least one, such as `A03`",
        ));
    }
}

/// Whether a tag names a CWE, such as `cwe-755`.
fn is_cwe_tag(tag: &str) -> bool {
    tag.strip_prefix("cwe-")
        .map(|number| !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit()))
        .unwrap_or(false)
}

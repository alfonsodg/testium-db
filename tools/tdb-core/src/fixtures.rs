//! Running every rule against its fixtures.
//!
//! A positive case must match at least once and a negative case must not match
//! at all, so a rule that stops matching, or starts matching too much, fails.
//! The runner uses the ast-grep crates directly: it compiles the rule core for
//! the grammar of the case and looks for matches in the parsed snippet.

use ast_grep_config::DeserializeEnv;
use ast_grep_core::tree_sitter::LanguageExt;

use crate::catalogue::{Catalogue, RuleEntry};
use crate::model::{FixtureCase, Language};

/// Whether a case must match or must not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaseKind {
    /// The rule must match the snippet at least once.
    Positive,
    /// The rule must not match the snippet at all.
    Negative,
}

impl CaseKind {
    /// Name used in messages.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
        }
    }
}

/// Outcome of one case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseResult {
    /// Identifier of the rule.
    pub rule_id: String,
    /// Whether the case must match or must not match.
    pub kind: CaseKind,
    /// Name of the case.
    pub name: String,
    /// Language the snippet was parsed with.
    pub language: Language,
    /// How many times the rule matched.
    pub matches: usize,
    /// Text of the first match, when there is one.
    pub first_match: Option<String>,
    /// What is wrong, when the case fails.
    pub problem: Option<String>,
}

impl CaseResult {
    /// Whether the case passed.
    pub fn passed(&self) -> bool {
        self.problem.is_none()
    }

    /// Path-style location of the case, for messages.
    pub fn location(&self) -> String {
        format!(
            "{}: {} case `{}`",
            self.rule_id,
            self.kind.name(),
            self.name
        )
    }
}

/// Run every case of every rule that can be compiled.
pub fn run_catalogue(catalogue: &Catalogue) -> Vec<CaseResult> {
    let mut results = Vec::new();
    for rule in catalogue.usable() {
        results.extend(run_rule(rule));
    }
    results
}

/// Run every case of one rule.
pub fn run_rule(rule: &RuleEntry) -> Vec<CaseResult> {
    let (Some(meta), Some(core), Some(fixtures)) = (&rule.meta, &rule.core, &rule.fixtures) else {
        return Vec::new();
    };
    let Some(file) = &fixtures.file else {
        return Vec::new();
    };
    let mut results = Vec::with_capacity(file.positive.len() + file.negative.len());
    for case in &file.positive {
        results.push(run_case(
            &meta.id,
            meta.languages[0],
            core,
            CaseKind::Positive,
            case,
        ));
    }
    for case in &file.negative {
        results.push(run_case(
            &meta.id,
            meta.languages[0],
            core,
            CaseKind::Negative,
            case,
        ));
    }
    results
}

/// Run one case.
fn run_case(
    rule_id: &str,
    primary: Language,
    core: &ast_grep_config::SerializableRuleCore,
    kind: CaseKind,
    case: &FixtureCase,
) -> CaseResult {
    let language = case.language.unwrap_or(primary);
    let path = case
        .path
        .clone()
        .unwrap_or_else(|| language.default_path().to_string());
    let mut result = CaseResult {
        rule_id: rule_id.to_string(),
        kind,
        name: case.name.clone(),
        language,
        matches: 0,
        first_match: None,
        problem: None,
    };

    let support = language.support(&path);
    let matcher = match core.get_matcher(DeserializeEnv::new(support)) {
        Ok(matcher) => matcher,
        Err(error) => {
            result.problem = Some(format!(
                "the rule core does not compile for `{}`: {error}",
                language.name()
            ));
            return result;
        }
    };

    let ast = support.ast_grep(&case.code);
    if ast.root().get_inner_node().has_error() {
        result.problem = Some(
            "the snippet does not parse; a fixture has to be code the grammar accepts".to_string(),
        );
        return result;
    }

    for found in ast.root().find_all(matcher) {
        result.matches += 1;
        if result.first_match.is_none() {
            result.first_match = Some(snippet(found.get_node().text().as_ref()));
        }
    }

    match kind {
        CaseKind::Positive if result.matches == 0 => {
            result.problem =
                Some("the rule must match this snippet at least once and matched nothing".into());
        }
        CaseKind::Negative if result.matches > 0 => {
            result.problem = Some(format!(
                "the rule must not match this snippet and matched {} time(s), first `{}`",
                result.matches,
                result.first_match.clone().unwrap_or_default()
            ));
        }
        _ => {}
    }
    result
}

/// Shorten a matched text so a message stays readable.
fn snippet(text: &str) -> String {
    const LIMIT: usize = 80;
    let flattened = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flattened.chars().count() <= LIMIT {
        flattened
    } else {
        let kept: String = flattened.chars().take(LIMIT).collect();
        format!("{kept}…")
    }
}

#[cfg(test)]
mod tests {
    use super::{CaseKind, snippet};

    #[test]
    fn flattens_and_shortens_a_match() {
        assert_eq!(snippet("let a = 1;\nlet b = 2;"), "let a = 1; let b = 2;");
        assert!(snippet(&"x".repeat(200)).ends_with('…'));
    }

    #[test]
    fn names_the_kind_of_a_case() {
        assert_eq!(CaseKind::Positive.name(), "positive");
        assert_eq!(CaseKind::Negative.name(), "negative");
    }
}

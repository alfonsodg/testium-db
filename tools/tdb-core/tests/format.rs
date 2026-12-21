//! The format of a rule and of its fixtures: what the validator accepts and
//! what it refuses.

mod common;

use common::{Sandbox, eval_fixtures, eval_rule, fixtures, rule, unwrap_fixtures, unwrap_rule};
use tdb_core::{Violation, run_catalogue};

#[test]
fn a_valid_rule_passes_every_check() {
    let sandbox = Sandbox::new("valid-rule");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert_eq!(sandbox.codes(), Vec::<&str>::new());

    let results = run_catalogue(&sandbox.catalogue());
    assert_eq!(results.len(), 4);
    assert!(results.iter().all(|result| result.passed()), "{results:?}");
}

#[test]
fn a_valid_rule_in_another_language_passes() {
    let sandbox = Sandbox::new("valid-rule-python");
    sandbox.valid_rule(
        "python",
        "python-no-eval",
        &eval_rule("python-no-eval"),
        &eval_fixtures("python-no-eval"),
    );

    assert_eq!(sandbox.codes(), Vec::<&str>::new());

    let results = run_catalogue(&sandbox.catalogue());
    assert!(results.iter().all(|result| result.passed()), "{results:?}");
}

#[test]
fn a_rule_without_provenance_is_rejected() {
    let sandbox = Sandbox::new("missing-provenance");
    let content = unwrap_rule("rust-no-unwrap").replace(
        "provenance:\n  source: \"https://example.org/reference\"\n  author: \"test suite\"\n  licence: MIT\n  original: true\n",
        "",
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    let codes = sandbox.codes();
    assert!(codes.contains(&"schema.rule"), "{codes:?}");
    assert!(codes.contains(&"rule.parse"), "{codes:?}");
}

#[test]
fn an_identifier_outside_the_shape_is_rejected() {
    let sandbox = Sandbox::new("bad-id");
    let content = unwrap_rule("Rust-No-Unwrap");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    let violations = sandbox.violations();
    assert!(
        violations
            .iter()
            .any(|violation| violation.code == "schema.rule"
                && violation.message.contains("pattern")),
        "{violations:?}"
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.code == "rule.id_mismatch"),
        "{violations:?}"
    );
}

#[test]
fn a_severity_outside_the_values_is_rejected() {
    let sandbox = Sandbox::new("bad-severity");
    let content = unwrap_rule("rust-no-unwrap").replace("severity: major", "severity: huge");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn a_quality_outside_the_values_is_rejected() {
    let sandbox = Sandbox::new("bad-quality");
    let content = unwrap_rule("rust-no-unwrap").replace("quality: reliability", "quality: vibes");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn a_status_outside_the_values_is_rejected() {
    let sandbox = Sandbox::new("bad-status");
    let content = unwrap_rule("rust-no-unwrap").replace("status: ready", "status: draft");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn an_effort_outside_the_format_is_rejected() {
    let sandbox = Sandbox::new("bad-effort");
    let content = unwrap_rule("rust-no-unwrap").replace("effort: 10m", "effort: 10 minutes");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn a_rule_without_precision_is_rejected() {
    let sandbox = Sandbox::new("missing-precision");
    let content = unwrap_rule("rust-no-unwrap").replace("precision: \"\"\n", "");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn an_unknown_field_is_rejected() {
    let sandbox = Sandbox::new("unknown-field");
    let content = format!("{}extra: 1\n", unwrap_rule("rust-no-unwrap"));
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"schema.rule"));
}

#[test]
fn a_rule_outside_a_language_directory_is_rejected() {
    let sandbox = Sandbox::new("bad-directory");
    sandbox.valid_rule(
        "klingon",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"rule.language_dir"));
}

#[test]
fn a_duplicated_identifier_is_rejected() {
    let sandbox = Sandbox::new("duplicate-id");
    sandbox.valid_rule(
        "rust",
        "shared-id",
        &unwrap_rule("shared-id"),
        &unwrap_fixtures("shared-id"),
    );
    sandbox.valid_rule(
        "python",
        "shared-id",
        &eval_rule("shared-id"),
        &eval_fixtures("shared-id"),
    );

    let violations = sandbox.violations();
    let duplicates: Vec<&Violation> = violations
        .iter()
        .filter(|violation| violation.code == "rule.duplicate_id")
        .collect();
    assert_eq!(duplicates.len(), 2, "{violations:?}");
}

#[test]
fn a_security_rule_without_a_cwe_tag_is_rejected() {
    let sandbox = Sandbox::new("security-without-cwe");
    let content = rule(
        "python-no-eval",
        "python",
        "security",
        "injection",
        "  pattern: eval($CODE)\n",
        "MIT",
    );
    sandbox.valid_rule(
        "python",
        "python-no-eval",
        &content,
        &eval_fixtures("python-no-eval"),
    );

    assert!(sandbox.codes().contains(&"rule.security_cwe"));
}

#[test]
fn fixtures_with_one_case_of_a_kind_are_rejected() {
    let sandbox = Sandbox::new("few-fixtures");
    let content = fixtures(
        "rust-no-unwrap",
        "rust",
        &["fn read() -> u8 {\n    load().unwrap()\n}"],
        &[
            "fn read() -> u8 {\n    load().expect(\"x\")\n}",
            "fn read() -> u8 {\n    load()\n}",
        ],
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &content,
    );

    assert!(sandbox.codes().contains(&"schema.fixtures"));
}

#[test]
fn a_rule_without_fixtures_is_rejected() {
    let sandbox = Sandbox::new("missing-fixtures");
    sandbox.rule("rust", "rust-no-unwrap", &unwrap_rule("rust-no-unwrap"));

    assert!(sandbox.codes().contains(&"fixtures.missing"));
}

#[test]
fn fixtures_of_another_rule_are_rejected() {
    let sandbox = Sandbox::new("fixtures-mismatch");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &unwrap_fixtures("rust-no-other"),
    );

    assert!(sandbox.codes().contains(&"fixtures.rule_mismatch"));
}

#[test]
fn the_catalogue_version_follows_the_content() {
    let sandbox = Sandbox::new("catalogue-version");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &unwrap_fixtures("rust-no-unwrap"),
    );
    let before = sandbox.catalogue().catalogue_version();

    sandbox.rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap").replace("effort: 10m", "effort: 20m"),
    );
    let after = sandbox.catalogue().catalogue_version();

    assert_ne!(before, after);
    assert_eq!(before.len(), 64);
}

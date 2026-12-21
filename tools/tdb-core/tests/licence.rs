//! The licence gate: declared licences, rejected sources and provenance.

mod common;

use common::{Sandbox, rule, unwrap_fixtures, unwrap_rule};

#[test]
fn a_rejected_licence_fails_the_gate() {
    for licence in [
        "SSALv1",
        "Semgrep Rules License v1.0",
        "AGPL-3.0",
        "GPL-3.0-only",
    ] {
        let sandbox = Sandbox::new(&format!("licence-{}", licence.replace(' ', "-")));
        let content = rule(
            "rust-no-unwrap",
            "rust",
            "reliability",
            "cwe-755",
            "  pattern: $EXPR.unwrap()\n",
            licence,
        );
        sandbox.valid_rule(
            "rust",
            "rust-no-unwrap",
            &content,
            &unwrap_fixtures("rust-no-unwrap"),
        );

        let codes = sandbox.codes();
        assert!(codes.contains(&"licence.rejected"), "{licence}: {codes:?}");
    }
}

#[test]
fn an_unknown_licence_fails_the_gate() {
    let sandbox = Sandbox::new("licence-unknown");
    let content = rule(
        "rust-no-unwrap",
        "rust",
        "reliability",
        "cwe-755",
        "  pattern: $EXPR.unwrap()\n",
        "Beerware",
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"licence.unknown"));
}

#[test]
fn every_allowlisted_licence_passes_the_gate() {
    for licence in [
        "MIT",
        "Apache-2.0",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "ISC",
        "CC0-1.0",
    ] {
        let sandbox = Sandbox::new(&format!("licence-ok-{licence}"));
        let content = rule(
            "rust-no-unwrap",
            "rust",
            "reliability",
            "cwe-755",
            "  pattern: $EXPR.unwrap()\n",
            licence,
        );
        sandbox.valid_rule(
            "rust",
            "rust-no-unwrap",
            &content,
            &unwrap_fixtures("rust-no-unwrap"),
        );

        assert_eq!(sandbox.codes(), Vec::<&str>::new(), "{licence}");
    }
}

#[test]
fn text_from_a_rejected_source_fails_the_gate() {
    let sandbox = Sandbox::new("licence-marker");
    let content = unwrap_rule("rust-no-unwrap").replace(
        "A rule used by the tests",
        "Ported from the SonarQube analyzer",
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert!(sandbox.codes().contains(&"licence.marker"));
}

#[test]
fn a_derived_rule_without_source_licence_and_notes_is_rejected() {
    let sandbox = Sandbox::new("derived-rule");
    let content = unwrap_rule("rust-no-unwrap").replace("original: true", "original: false");
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    let codes = sandbox.codes();
    assert!(codes.contains(&"provenance.source_licence"), "{codes:?}");
    assert!(codes.contains(&"provenance.notes"), "{codes:?}");
}

#[test]
fn a_derived_rule_with_source_licence_and_notes_passes() {
    let sandbox = Sandbox::new("derived-rule-ok");
    let content = unwrap_rule("rust-no-unwrap").replace(
        "  original: true\n",
        "  original: false\n  source_licence: MIT\n  notes: \"Rewrote the pattern and the message.\"\n",
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &content,
        &unwrap_fixtures("rust-no-unwrap"),
    );

    assert_eq!(sandbox.codes(), Vec::<&str>::new());
}

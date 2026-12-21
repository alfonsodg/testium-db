//! Running a rule against its fixtures: a rule that stops matching, or starts
//! matching too much, has to fail.

mod common;

use common::{Sandbox, fixtures, unwrap_rule};
use tdb_core::run_catalogue;

#[test]
fn a_rule_that_stops_matching_fails_its_fixtures() {
    let sandbox = Sandbox::new("fixture-no-match");
    let content = fixtures(
        "rust-no-unwrap",
        "rust",
        &[
            "fn read() -> u8 {\n    load().expect(\"x\")\n}",
            "fn read() -> u8 {\n    load()\n}",
        ],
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

    let results = run_catalogue(&sandbox.catalogue());
    let failures: Vec<_> = results.iter().filter(|result| !result.passed()).collect();

    assert_eq!(failures.len(), 2, "{results:?}");
    assert!(
        failures[0]
            .problem
            .as_ref()
            .unwrap()
            .contains("matched nothing")
    );
}

#[test]
fn a_rule_that_matches_too_much_fails_its_fixtures() {
    let sandbox = Sandbox::new("fixture-over-match");
    let content = fixtures(
        "rust-no-unwrap",
        "rust",
        &[
            "fn read() -> u8 {\n    load().unwrap()\n}",
            "fn first(items: Vec<u8>) -> u8 {\n    items.first().unwrap().clone()\n}",
        ],
        &[
            "fn read() -> u8 {\n    load().unwrap()\n}",
            "fn read() -> u8 {\n    load()\n}",
        ],
    );
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &content,
    );

    let results = run_catalogue(&sandbox.catalogue());
    let failures: Vec<_> = results.iter().filter(|result| !result.passed()).collect();

    assert_eq!(failures.len(), 1, "{results:?}");
    assert!(
        failures[0]
            .problem
            .as_ref()
            .unwrap()
            .contains("must not match")
    );
}

#[test]
fn a_snippet_that_does_not_parse_fails() {
    let sandbox = Sandbox::new("fixture-broken");
    let content = fixtures(
        "rust-no-unwrap",
        "rust",
        &[
            "fn read( -> u8 {\n    load().unwrap()\n}",
            "fn read() -> u8 {\n    load().unwrap()\n}",
        ],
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

    let results = run_catalogue(&sandbox.catalogue());
    let failures: Vec<_> = results.iter().filter(|result| !result.passed()).collect();

    assert_eq!(failures.len(), 1, "{results:?}");
    assert!(
        failures[0]
            .problem
            .as_ref()
            .unwrap()
            .contains("does not parse")
    );
}

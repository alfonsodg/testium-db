//! The pack: deterministic bytes, the layout the specification names, the
//! checksum and the pointer published next to it, and the generated
//! documentation.

mod common;

use common::{Sandbox, build, packed_sandbox, walk, write_signing_key};
use tdb_core::{Project, Schemas, pack};

#[test]
fn a_pack_is_deterministic() {
    let sandbox = packed_sandbox("pack-deterministic");
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");

    let first = build(&project, &schemas);
    let second = build(&project, &schemas);

    assert_eq!(
        first.bytes, second.bytes,
        "the same input must give the same bytes"
    );
    assert_eq!(first.sha256, second.sha256);
}

#[test]
fn a_pack_built_from_a_second_checkout_has_the_same_bytes() {
    let sandbox = packed_sandbox("pack-second-checkout");
    let schemas = Schemas::embedded().expect("the schemas must load");
    let first = build(&Project::new(&sandbox.root), &schemas);

    let copy = Sandbox::new("pack-second-checkout-copy");
    for entry in walk(&sandbox.root.join("rules")) {
        let relative = entry
            .strip_prefix(&sandbox.root)
            .expect("the file is inside the sandbox");
        let content = std::fs::read_to_string(&entry).expect("the file must be readable");
        copy.write(&relative.to_string_lossy(), &content);
    }
    let second = build(&Project::new(&copy.root), &schemas);

    assert_eq!(first.bytes, second.bytes);
}

#[test]
fn a_pack_carries_the_files_the_specification_names() {
    let sandbox = packed_sandbox("pack-layout");
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);

    let paths = pack::entries(&built.bytes).expect("the pack must be readable");
    assert_eq!(paths.first().map(String::as_str), Some("manifest.json"));
    assert!(paths.contains(&"rules/rust/rust-no-unwrap.yml".to_string()));
    assert!(paths.contains(&"rules/rust/rust-no-unwrap.fixtures.yml".to_string()));
    assert!(paths.contains(&"rules/python/python-no-eval.yml".to_string()));
    assert!(paths.contains(&"CHANGELOG.md".to_string()));
    assert!(paths.contains(&"docs/RULES.md".to_string()));
    assert_eq!(paths.last().map(String::as_str), Some("CHECKSUMS.txt"));

    let manifest = built.manifest.clone();
    assert_eq!(manifest["pack"], "testium-db");
    assert_eq!(manifest["version"], "0.1.0");
    assert_eq!(manifest["target_schema_version"], "1.0.0");
    assert_eq!(manifest["rule_count"].as_u64(), Some(2));
    assert_eq!(manifest["licences"], serde_json::json!(["MIT"]));
    assert_eq!(manifest["catalogue_version"], built.catalogue_version);
    let rules = manifest["rules"]
        .as_array()
        .expect("rules must be an array");
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["id"], "python-no-eval");
    assert_eq!(rules[0]["licence"], "MIT");
    assert_eq!(rules[0]["precision"], "");
    assert_eq!(rules[0]["provenance"]["author"], "test suite");
    assert_eq!(rules[0]["sha256"].as_str().map(str::len), Some(64));

    let checksums = String::from_utf8(
        pack::read_entry(&built.bytes, "CHECKSUMS.txt").expect("the checksums must be readable"),
    )
    .expect("the checksums must be text");
    for line in checksums.lines() {
        let (digest, path) = line
            .split_once("  ")
            .expect("a checksum line has two fields");
        let data = pack::read_entry(&built.bytes, path).expect("the file must be in the pack");
        assert_eq!(tdb_core::hash::sha256_hex(&data), digest, "{path}");
    }
}

#[test]
fn the_manifest_carries_the_standards_of_a_rule() {
    let sandbox = packed_sandbox("pack-standards");
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);

    let rules = built.manifest["rules"]
        .as_array()
        .expect("rules must be an array");
    assert_eq!(rules[0]["id"], "python-no-eval");
    assert_eq!(rules[0]["standards"]["cwe"], serde_json::json!(["CWE-95"]));
    assert_eq!(
        rules[0]["standards"]["owasp-2021"],
        serde_json::json!(["A03"])
    );
    assert_eq!(
        rules[0]["standards"]["owasp-2025"],
        serde_json::json!(["A05"])
    );

    // A rule that declares no standards carries none.
    assert_eq!(rules[1]["id"], "rust-no-unwrap");
    assert!(rules[1]["standards"].is_null());
}

#[test]
fn writing_a_pack_publishes_its_checksum_and_the_latest_pointer() {
    let sandbox = packed_sandbox("pack-write");
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);
    let meta = project.meta().expect("the metadata must load");

    let out = sandbox.root.join("packs");
    let written = pack::write(&built, &meta, &out).expect("the pack must be written");

    assert_eq!(written.len(), 3);
    let tarball = std::fs::read(out.join("testium-db-0.1.0.tar.gz")).expect("the pack must exist");
    assert_eq!(tarball, built.bytes);
    let checksum = std::fs::read_to_string(out.join("testium-db-0.1.0.tar.gz.sha256"))
        .expect("the checksum must exist");
    assert_eq!(
        checksum,
        format!("{}  testium-db-0.1.0.tar.gz\n", built.sha256)
    );
    let latest = std::fs::read_to_string(out.join("latest.json")).expect("the pointer must exist");
    assert!(latest.contains(&built.catalogue_version));
}

#[test]
fn the_documentation_is_generated_from_the_metadata() {
    let sandbox = packed_sandbox("docs");
    let project = Project::new(&sandbox.root);
    let catalogue = project.load().expect("the catalogue must load");

    let first = project
        .render_docs(&catalogue)
        .expect("the docs must render");
    let second = project
        .render_docs(&catalogue)
        .expect("the docs must render");

    assert_eq!(first, second);
    assert!(first.contains("rust-no-unwrap"));
    assert!(first.contains("python-no-eval"));
    assert!(first.contains(&catalogue.catalogue_version()));
    assert!(first.contains("Do not edit by hand"));
}

#[test]
fn a_pack_carries_the_signature_block_when_the_public_key_exists() {
    let sandbox = packed_sandbox("pack-signature");
    write_signing_key(&sandbox);
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);

    assert_eq!(
        built.manifest["signature"],
        serde_json::json!({
            "algorithm": "minisign",
            "key_fingerprint": "DEC3EB8CC2763363",
            "public_key": "RWRjM3bCjOvD3jQXFzGj6aV5jbL2tr283/6W8ylD5D7QgNW6BoM+sVvF",
            "signed_file": "testium-db-0.1.0.tar.gz.sha256",
            "signature_file": "testium-db-0.1.0.tar.gz.sha256.minisig"
        })
    );
}

#[test]
fn a_pack_without_the_public_key_carries_no_signature_block() {
    let sandbox = packed_sandbox("pack-unsigned");
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);

    assert!(built.manifest.get("signature").is_none());
}

#[test]
fn an_incomplete_or_unknown_signature_block_fails_manifest_validation() {
    let sandbox = packed_sandbox("pack-signature-invalid");
    write_signing_key(&sandbox);
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");
    let built = build(&project, &schemas);

    assert!(schemas.manifest.validate(&built.manifest).is_empty());

    let mut incomplete = built.manifest.clone();
    incomplete["signature"]
        .as_object_mut()
        .expect("the signature must be an object")
        .remove("public_key");
    assert!(
        !schemas.manifest.validate(&incomplete).is_empty(),
        "a signature block without every required field must fail validation"
    );

    let mut unknown = built.manifest.clone();
    unknown["signature"]["unexpected"] = serde_json::json!("extra");
    assert!(
        !schemas.manifest.validate(&unknown).is_empty(),
        "a signature block with an unknown key must fail validation"
    );
}

#[test]
fn a_signed_pack_is_still_deterministic() {
    let sandbox = packed_sandbox("pack-signature-deterministic");
    write_signing_key(&sandbox);
    let project = Project::new(&sandbox.root);
    let schemas = Schemas::embedded().expect("the schemas must load");

    let first = build(&project, &schemas);
    let second = build(&project, &schemas);

    assert_eq!(
        first.bytes, second.bytes,
        "the same input must give the same bytes, signature block included"
    );
    assert_eq!(first.manifest["signature"], second.manifest["signature"]);
    let signature = first.manifest["signature"]
        .as_object()
        .expect("the signature must be an object");
    assert_eq!(signature.len(), 5);
    // The block is static: no timestamp or other per-build value is written
    // into the manifest (provenance timestamps live in SIGNATURE.json, one
    // release artifact among others, never inside the pack).
    assert!(signature.get("signed_at").is_none());
    assert!(signature.get("timestamp").is_none());
}

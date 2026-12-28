//! Shared scaffolding of the tool tests: a throwaway catalogue repository and
//! the rule and fixtures documents the tests write into it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use tdb_core::{Catalogue, Policy, Project, Schemas, Violation, pack};

/// A throwaway catalogue repository.
pub struct Sandbox {
    /// Root of the repository.
    pub root: PathBuf,
}

impl Sandbox {
    /// Create an empty repository.
    pub fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("rules")).expect("the sandbox must be created");
        let sandbox = Self { root };
        sandbox.write(
            "catalogue.json",
            "{\n  \"pack\": \"testium-db\",\n  \"version\": \"0.1.0\",\n  \"target_schema_version\": \"1.0.0\"\n}\n",
        );
        sandbox.write("CHANGELOG.md", "# Changelog\n\n## 0.1.0\n\n- First pack.\n");
        sandbox
    }

    /// Write a file of the repository.
    pub fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("the directory must be created");
        }
        std::fs::write(path, content).expect("the file must be written");
    }

    /// Write a rule file.
    pub fn rule(&self, language: &str, id: &str, content: &str) {
        self.write(&format!("rules/{language}/{id}.yml"), content);
    }

    /// Write a fixtures file.
    pub fn fixtures(&self, language: &str, id: &str, content: &str) {
        self.write(&format!("rules/{language}/{id}.fixtures.yml"), content);
    }

    /// Write a complete rule with its fixtures.
    pub fn valid_rule(&self, language: &str, id: &str, content: &str, fixtures: &str) {
        self.rule(language, id, content);
        self.fixtures(language, id, fixtures);
    }

    /// Read the catalogue.
    pub fn catalogue(&self) -> Catalogue {
        Project::new(&self.root)
            .load()
            .expect("the catalogue must load")
    }

    /// Every violation of the catalogue.
    pub fn violations(&self) -> Vec<Violation> {
        let schemas = Schemas::embedded().expect("the schemas must load");
        let policy = Policy::embedded().expect("the policy must load");
        self.catalogue()
            .validate(&schemas.rule, &schemas.fixtures, &policy)
    }

    /// Codes of the violations, for concise assertions.
    pub fn codes(&self) -> Vec<&'static str> {
        self.violations()
            .into_iter()
            .map(|violation| violation.code)
            .collect()
    }
}

/// A rule with everything the format requires.
pub fn rule(
    id: &str,
    language: &str,
    quality: &str,
    tags: &str,
    core: &str,
    licence: &str,
) -> String {
    rule_with_standards(id, language, quality, tags, "", core, licence)
}

/// A rule that declares a `standards` block; an empty block declares none.
pub fn rule_with_standards(
    id: &str,
    language: &str,
    quality: &str,
    tags: &str,
    standards: &str,
    core: &str,
    licence: &str,
) -> String {
    format!(
        "id: {id}\n\
         title: A rule used by the tests\n\
         message: \"Fix the pattern this rule reports.\"\n\
         severity: major\n\
         quality: {quality}\n\
         languages: [{language}]\n\
         tags: [{tags}]\n\
         {standards}\
         effort: 10m\n\
         status: ready\n\
         precision: \"\"\n\
         rule:\n\
         {core}\
         provenance:\n\
         \x20 source: \"https://example.org/reference\"\n\
         \x20 author: \"test suite\"\n\
         \x20 licence: {licence}\n\
         \x20 original: true\n"
    )
}

/// One fixture case.
pub fn case(name: &str, language: &str, code: &str) -> String {
    let mut out = format!("  - name: {name}\n    language: {language}\n    code: |\n");
    for line in code.lines() {
        out.push_str("      ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// A fixtures file with the given cases.
pub fn fixtures(id: &str, language: &str, positive: &[&str], negative: &[&str]) -> String {
    let mut out = format!("rule: {id}\npositive:\n");
    for (index, code) in positive.iter().enumerate() {
        out.push_str(&case(&format!("positive {index}"), language, code));
    }
    out.push_str("negative:\n");
    for (index, code) in negative.iter().enumerate() {
        out.push_str(&case(&format!("negative {index}"), language, code));
    }
    out
}

/// A Rust rule that reports `unwrap()`.
pub fn unwrap_rule(id: &str) -> String {
    rule(
        id,
        "rust",
        "reliability",
        "cwe-755",
        "  pattern: $EXPR.unwrap()\n",
        "MIT",
    )
}

/// Fixtures of the `unwrap` rule.
pub fn unwrap_fixtures(id: &str) -> String {
    fixtures(
        id,
        "rust",
        &[
            "fn read() -> Result<u8, ()> {\n    let value = load().unwrap();\n    Ok(value)\n}",
            "fn first(items: Vec<u8>) -> u8 {\n    items.first().unwrap().clone()\n}",
        ],
        &[
            "fn read() -> Result<u8, ()> {\n    let value = load().expect(\"configured\");\n    Ok(value)\n}",
            "fn read() -> Result<u8, ()> {\n    let value = load()?;\n    Ok(value)\n}",
        ],
    )
}

/// A Python rule that reports `eval`.
pub fn eval_rule(id: &str) -> String {
    rule_with_standards(
        id,
        "python",
        "security",
        "cwe-95",
        STANDARDS,
        "  pattern: eval($CODE)\n",
        "MIT",
    )
}

/// The `standards` block of a security rule, with a CWE and both editions.
pub const STANDARDS: &str =
    "standards:\n  cwe: [CWE-95]\n  owasp-2021: [A03]\n  owasp-2025: [A05]\n";

/// Fixtures of the `eval` rule.
pub fn eval_fixtures(id: &str) -> String {
    fixtures(
        id,
        "python",
        &[
            "def run(text):\n    return eval(text)",
            "result = eval(\"1 + 1\")",
        ],
        &[
            "def run(text):\n    return evaluate(text)",
            "print(\"1 + 1\")",
        ],
    )
}

/// The committed minisign public key of the repository.
pub const SIGNING_PUBLIC_KEY: &str = "untrusted comment: minisign public key DEC3EB8CC2763363\n\
     RWRjM3bCjOvD3jQXFzGj6aV5jbL2tr283/6W8ylD5D7QgNW6BoM+sVvF\n";

/// Write the minisign public key into a sandbox, as the repository carries it
/// at `keys/testium-db.pub`.
pub fn write_signing_key(sandbox: &Sandbox) {
    sandbox.write("keys/testium-db.pub", SIGNING_PUBLIC_KEY);
}

/// A catalogue with two rules in two languages, ready to be packed.
pub fn packed_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox.valid_rule(
        "rust",
        "rust-no-unwrap",
        &unwrap_rule("rust-no-unwrap"),
        &unwrap_fixtures("rust-no-unwrap"),
    );
    sandbox.valid_rule(
        "python",
        "python-no-eval",
        &eval_rule("python-no-eval"),
        &eval_fixtures("python-no-eval"),
    );
    sandbox
}

/// Build a pack from a project.
pub fn build(project: &Project, schemas: &Schemas) -> pack::Pack {
    let catalogue = project.load().expect("the catalogue must load");
    let meta = project.meta().expect("the metadata must load");
    let changelog = project.changelog().expect("the changelog must load");
    let documentation = project
        .render_docs(&catalogue)
        .expect("the documentation must render");
    pack::build(
        &catalogue,
        &meta,
        &changelog,
        &documentation,
        &schemas.manifest,
    )
    .expect("the pack must build")
}

/// Every file under a directory.
pub fn walk(directory: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let entries = std::fs::read_dir(directory).expect("the directory must be readable");
    for entry in entries {
        let path = entry.expect("the entry must be readable").path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out.sort();
    out
}

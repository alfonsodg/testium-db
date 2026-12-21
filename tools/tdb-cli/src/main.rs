//! Command line of the catalogue tools.
//!
//! Every subcommand reads the catalogue of a repository and reports what it
//! finds. Exit codes: `0` when everything passes, `1` when the catalogue has
//! violations or failing fixtures, `2` when the tool itself cannot work.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use tdb_core::{Catalogue, Project, Schemas, Violation, pack, run_catalogue};

/// Tools of the testium-db rule catalogue.
#[derive(Debug, Parser)]
#[command(
    name = "testium-db",
    version,
    about = "Validate a rule catalogue, run its fixtures, apply the licence gate and build a pack"
)]
struct Cli {
    /// Root of the catalogue repository.
    #[arg(long, global = true, default_value = ".")]
    root: PathBuf,
    /// Directory that holds the rules; defaults to `<root>/rules`.
    #[arg(long, global = true)]
    rules: Option<PathBuf>,
    /// Subcommand to run.
    #[command(subcommand)]
    command: Command,
}

/// What to do.
#[derive(Debug, Subcommand)]
enum Command {
    /// Check the format, the identity, the rule cores, the provenance and the fixtures files.
    Validate,
    /// Run every rule against its fixtures.
    Fixtures,
    /// Apply the licence gate: declared licences, provenance and rejected-source markers.
    Licence,
    /// Generate the documentation of the rules.
    Docs {
        /// Where to write it; defaults to `<root>/docs/RULES.md`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Build the pack: manifest, rules, fixtures, checksums, changelog and documentation.
    Pack {
        /// Where to write it; defaults to `<root>/packs`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run every check, then generate the documentation and build the pack.
    All {
        /// Where to write the pack; defaults to `<root>/packs`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}

/// Run the command line and report whether the catalogue is sound.
fn run() -> Result<bool> {
    let cli = Cli::parse();
    let project = match &cli.rules {
        Some(rules) => Project::with_rules_dir(&cli.root, rules),
        None => Project::new(&cli.root),
    };
    let catalogue = project.load().context("cannot read the catalogue")?;
    let schemas = project.schemas().context("cannot read the schemas")?;
    let policy = project.policy().context("cannot read the licence policy")?;
    let violations = catalogue.validate(&schemas.rule, &schemas.fixtures, &policy);

    match &cli.command {
        Command::Validate => {
            report_violations(&violations);
            println!(
                "validate: {} rules, {} violations",
                catalogue.rules.len(),
                violations.len()
            );
            Ok(violations.is_empty())
        }
        Command::Licence => {
            let licence: Vec<&Violation> = violations
                .iter()
                .filter(|violation| {
                    violation.code.starts_with("licence.")
                        || violation.code.starts_with("provenance.")
                })
                .collect();
            for violation in &licence {
                eprintln!("error: {violation}");
            }
            println!(
                "licence: {} rules checked, {} violations",
                catalogue.rules.len(),
                licence.len()
            );
            Ok(licence.is_empty())
        }
        Command::Fixtures => {
            let results = run_catalogue(&catalogue);
            let failures = report_fixtures(&results);
            println!("fixtures: {} cases, {} failures", results.len(), failures);
            Ok(failures == 0)
        }
        Command::Docs { out } => {
            if !report_and_check(&violations) {
                return Ok(false);
            }
            let path = out
                .clone()
                .unwrap_or_else(|| project.root.join("docs/RULES.md"));
            let text = project.render_docs(&catalogue)?;
            write_file(&path, text.as_bytes())?;
            println!("docs: wrote {}", path.display());
            Ok(true)
        }
        Command::Pack { out } => {
            if !report_and_check(&violations) {
                return Ok(false);
            }
            let results = run_catalogue(&catalogue);
            if report_fixtures(&results) > 0 {
                return Ok(false);
            }
            build_pack(&project, &catalogue, &schemas, out.clone())?;
            Ok(true)
        }
        Command::All { out } => {
            if !report_and_check(&violations) {
                return Ok(false);
            }
            let results = run_catalogue(&catalogue);
            if report_fixtures(&results) > 0 {
                return Ok(false);
            }
            let path = project.root.join("docs/RULES.md");
            let text = project.render_docs(&catalogue)?;
            write_file(&path, text.as_bytes())?;
            println!("docs: wrote {}", path.display());
            build_pack(&project, &catalogue, &schemas, out.clone())?;
            Ok(true)
        }
    }
}

/// Print the violations and report whether the catalogue may be used.
fn report_and_check(violations: &[Violation]) -> bool {
    report_violations(violations);
    if violations.is_empty() {
        true
    } else {
        eprintln!("error: the catalogue has violations; nothing was written");
        false
    }
}

/// Print every violation.
fn report_violations(violations: &[Violation]) {
    for violation in violations {
        eprintln!("error: {violation}");
    }
}

/// Print the failing fixtures and return how many failed.
fn report_fixtures(results: &[tdb_core::CaseResult]) -> usize {
    let mut failures = 0;
    for result in results {
        if let Some(problem) = &result.problem {
            failures += 1;
            eprintln!("error: {}: {problem}", result.location());
        }
    }
    failures
}

/// Build the pack and print what was written.
fn build_pack(
    project: &Project,
    catalogue: &Catalogue,
    schemas: &Schemas,
    out: Option<PathBuf>,
) -> Result<()> {
    let meta = project.meta().context("cannot read catalogue.json")?;
    let changelog = project.changelog().context("cannot read CHANGELOG.md")?;
    let documentation = project.render_docs(catalogue)?;
    let built = pack::build(
        catalogue,
        &meta,
        &changelog,
        &documentation,
        &schemas.manifest,
    )
    .context("cannot build the pack")?;
    let directory = out.unwrap_or_else(|| project.root.join("packs"));
    let written = pack::write(&built, &meta, &directory).context("cannot write the pack")?;

    println!("pack: {}", built.file_name);
    println!("  catalogue version: {}", built.catalogue_version);
    println!("  rules: {}", catalogue.rules.len());
    println!("  sha256: {}", built.sha256);
    for path in written {
        println!("  wrote {}", path.display());
    }
    Ok(())
}

/// Write a file, creating its directory when needed.
fn write_file(path: &std::path::Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    std::fs::write(path, data).with_context(|| format!("cannot write {}", path.display()))
}

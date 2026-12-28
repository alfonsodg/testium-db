//! Building the pack: the immutable, versioned artifact a consumer downloads.
//!
//! The pack is a gzipped tar with a fixed layout and no timestamp anywhere, so
//! the same catalogue produces the same bytes. The tar metadata is normalised
//! (mode, owner, modification time) and the gzip header carries no date.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::catalogue::Catalogue;
use crate::error::Error;
use crate::hash::sha256_hex;
use crate::model::{ManifestSignature, PackMeta, Provenance, Standards};
use crate::schema::Schema;

/// Name the pack builder puts in the manifest.
pub const GENERATOR: &str = concat!("testium-db-tools/", env!("CARGO_PKG_VERSION"));

/// One file of the pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFile {
    /// Path inside the pack.
    pub path: String,
    /// Content of the file.
    pub data: Vec<u8>,
}

/// A pack built in memory.
#[derive(Debug, Clone)]
pub struct Pack {
    /// Name of the tarball, `testium-db-<version>.tar.gz`.
    pub file_name: String,
    /// The tarball itself.
    pub bytes: Vec<u8>,
    /// SHA-256 of the tarball.
    pub sha256: String,
    /// Catalogue version the pack was built from.
    pub catalogue_version: String,
    /// The manifest, as it is written in the pack.
    pub manifest: Value,
    /// Files inside the pack, in the order they are stored.
    pub files: Vec<PackFile>,
}

/// Entry of the manifest.
#[derive(Debug, Serialize)]
struct ManifestRule {
    id: String,
    path: String,
    fixtures: String,
    languages: Vec<String>,
    severity: String,
    quality: String,
    status: String,
    precision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    standards: Option<Standards>,
    licence: String,
    provenance: Provenance,
    sha256: String,
    fixtures_sha256: String,
}

/// The manifest.
#[derive(Debug, Serialize)]
struct Manifest {
    pack: String,
    version: String,
    catalogue_version: String,
    target_schema_version: String,
    generator: String,
    rule_count: usize,
    licences: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signature: Option<ManifestSignature>,
    rules: Vec<ManifestRule>,
}

/// Pointer published next to the versions.
#[derive(Debug, Serialize)]
struct Latest {
    pack: String,
    version: String,
    catalogue_version: String,
    target_schema_version: String,
    file: String,
    sha256: String,
}

/// Read `catalogue.json`.
pub fn read_meta(root: &Path) -> Result<PackMeta, Error> {
    let path = root.join("catalogue.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| Error::read(path.display().to_string(), error))?;
    serde_json::from_str(&text)
        .map_err(|error| Error::parse(path.display().to_string(), error.to_string()))
}

/// Read `CHANGELOG.md`, which travels inside the pack.
pub fn read_changelog(root: &Path) -> Result<String, Error> {
    let path = root.join("CHANGELOG.md");
    std::fs::read_to_string(&path).map_err(|error| Error::read(path.display().to_string(), error))
}

/// Build a pack from a catalogue.
///
/// `rules_doc` is the generated `docs/RULES.md`, so the documentation inside
/// the pack is always the one of this catalogue version.
pub fn build(
    catalogue: &Catalogue,
    meta: &PackMeta,
    changelog: &str,
    rules_doc: &str,
    manifest_schema: &Schema,
) -> Result<Pack, Error> {
    for rule in &catalogue.rules {
        if !rule.is_usable() {
            return Err(Error::Invalid(format!(
                "{} does not pass the format checks; run the validator before building a pack",
                rule.rel_path
            )));
        }
    }

    let catalogue_version = catalogue.catalogue_version();
    let file_name = format!("{}-{}.tar.gz", meta.pack, meta.version);
    let signature = signature_for(catalogue, &file_name)?;
    let manifest = build_manifest(catalogue, meta, &catalogue_version, signature);
    let manifest_value = serde_json::to_value(&manifest)
        .map_err(|error| Error::Invalid(format!("the manifest cannot be serialised: {error}")))?;
    let violations = manifest_schema.validate(&manifest_value);
    if !violations.is_empty() {
        let details = violations
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(Error::Invalid(format!(
            "the manifest does not satisfy schema/manifest.schema.json: {details}"
        )));
    }
    let mut manifest_bytes = serde_json::to_vec_pretty(&manifest_value)
        .map_err(|error| Error::Invalid(format!("the manifest cannot be written: {error}")))?;
    manifest_bytes.push(b'\n');

    let mut files = vec![PackFile {
        path: "manifest.json".to_string(),
        data: manifest_bytes,
    }];
    for rule in &catalogue.rules {
        files.push(PackFile {
            path: rule.rel_path.clone(),
            data: rule.text.as_bytes().to_vec(),
        });
        if let Some(fixtures) = &rule.fixtures {
            files.push(PackFile {
                path: fixtures.rel_path.clone(),
                data: fixtures.text.as_bytes().to_vec(),
            });
        }
    }
    files.push(PackFile {
        path: "CHANGELOG.md".to_string(),
        data: changelog.as_bytes().to_vec(),
    });
    files.push(PackFile {
        path: "docs/RULES.md".to_string(),
        data: rules_doc.as_bytes().to_vec(),
    });

    let checksums = render_checksums(&files);
    files.push(PackFile {
        path: "CHECKSUMS.txt".to_string(),
        data: checksums.into_bytes(),
    });

    let bytes = compress(&files)?;

    Ok(Pack {
        sha256: sha256_hex(&bytes),
        file_name,
        bytes,
        catalogue_version,
        manifest: manifest_value,
        files,
    })
}

/// Write a pack, its checksum and the `latest` pointer into a directory.
pub fn write(pack: &Pack, meta: &PackMeta, out_dir: &Path) -> Result<Vec<PathBuf>, Error> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| Error::write(out_dir.display().to_string(), error))?;

    let tarball = out_dir.join(&pack.file_name);
    write_file(&tarball, &pack.bytes)?;

    let checksum = out_dir.join(format!("{}.sha256", pack.file_name));
    write_file(
        &checksum,
        format!("{}  {}\n", pack.sha256, pack.file_name).as_bytes(),
    )?;

    let latest = Latest {
        pack: meta.pack.clone(),
        version: meta.version.clone(),
        catalogue_version: pack.catalogue_version.clone(),
        target_schema_version: meta.target_schema_version.clone(),
        file: pack.file_name.clone(),
        sha256: pack.sha256.clone(),
    };
    let mut latest_bytes = serde_json::to_vec_pretty(&latest)
        .map_err(|error| Error::Invalid(format!("the pointer cannot be written: {error}")))?;
    latest_bytes.push(b'\n');
    let latest_path = out_dir.join("latest.json");
    write_file(&latest_path, &latest_bytes)?;

    Ok(vec![tarball, checksum, latest_path])
}

/// Build the manifest of a catalogue.
fn build_manifest(
    catalogue: &Catalogue,
    meta: &PackMeta,
    catalogue_version: &str,
    signature: Option<ManifestSignature>,
) -> Manifest {
    let mut rules: Vec<ManifestRule> = catalogue
        .rules
        .iter()
        .filter_map(|rule| {
            let rule_meta = rule.meta.as_ref()?;
            let fixtures = rule.fixtures.as_ref()?;
            Some(ManifestRule {
                id: rule_meta.id.clone(),
                path: rule.rel_path.clone(),
                fixtures: fixtures.rel_path.clone(),
                languages: rule_meta
                    .languages
                    .iter()
                    .map(|language| language.name().to_string())
                    .collect(),
                severity: rule_meta.severity.name().to_string(),
                quality: rule_meta.quality.name().to_string(),
                status: rule_meta.status.name().to_string(),
                precision: rule_meta.precision.clone(),
                standards: rule_meta.standards.clone(),
                licence: rule_meta.provenance.licence.clone(),
                provenance: rule_meta.provenance.clone(),
                sha256: rule.sha256.clone(),
                fixtures_sha256: fixtures.sha256.clone(),
            })
        })
        .collect();
    rules.sort_by(|left, right| left.id.cmp(&right.id));
    let licences: Vec<String> = rules
        .iter()
        .map(|rule| rule.licence.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    Manifest {
        pack: meta.pack.clone(),
        version: meta.version.clone(),
        catalogue_version: catalogue_version.to_string(),
        target_schema_version: meta.target_schema_version.clone(),
        generator: GENERATOR.to_string(),
        rule_count: rules.len(),
        licences,
        signature,
        rules,
    }
}

/// Signature block for a pack, when the repository carries a public key.
///
/// The repository root is the parent of the rules directory, which is where
/// `keys/testium-db.pub` lives in the published layout. When the file is
/// absent the block is omitted, as it was before schema `1.2.0`.
fn signature_for(
    catalogue: &Catalogue,
    file_name: &str,
) -> Result<Option<ManifestSignature>, Error> {
    let root = catalogue.rules_dir.parent().unwrap_or(Path::new(""));
    read_signature(root, file_name)
}

/// Read the signature block from `<root>/keys/testium-db.pub`.
///
/// The fingerprint is parsed from the comment line
/// (`untrusted comment: minisign public key <FINGERPRINT>`) and the public key
/// from the second line. `signed_file` is `<pack file>.sha256` and
/// `signature_file` is `<signed_file>.minisig`. When the public key file does
/// not exist, `Ok(None)` is returned.
pub fn read_signature(root: &Path, file_name: &str) -> Result<Option<ManifestSignature>, Error> {
    let path = root.join("keys/testium-db.pub");
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(parse_public_key(&path, &text, file_name)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::read(path.display().to_string(), error)),
    }
}

/// Parse a minisign public key file into a manifest signature block.
fn parse_public_key(path: &Path, text: &str, file_name: &str) -> Result<ManifestSignature, Error> {
    let invalid = |message: &str| {
        Error::parse(
            path.display().to_string(),
            format!("the minisign public key is not usable: {message}"),
        )
    };
    let mut lines = text.lines();
    let comment = lines.next().ok_or_else(|| {
        invalid("the file is empty; expected a comment line and a public key line")
    })?;
    let fingerprint = comment
        .strip_prefix("untrusted comment: minisign public key ")
        .ok_or_else(|| invalid("the first line is not a minisign public key comment"))?
        .trim();
    if fingerprint.is_empty() {
        return Err(invalid("the fingerprint in the comment line is empty"));
    }
    let public_key = lines
        .next()
        .ok_or_else(|| invalid("the public key line is missing"))?
        .trim();
    if public_key.is_empty() {
        return Err(invalid("the public key line is empty"));
    }
    let signed_file = format!("{file_name}.sha256");
    let signature_file = format!("{signed_file}.minisig");
    Ok(ManifestSignature {
        algorithm: "minisign".to_string(),
        key_fingerprint: fingerprint.to_string(),
        public_key: public_key.to_string(),
        signed_file,
        signature_file,
    })
}

/// Render `CHECKSUMS.txt`: one line per file, sorted by path.
fn render_checksums(files: &[PackFile]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}  {}\n", sha256_hex(&file.data), file.path))
        .collect();
    lines.sort();
    lines.concat()
}

/// Pack the files into a deterministic gzipped tar.
fn compress(files: &[PackFile]) -> Result<Vec<u8>, Error> {
    let mut tar_bytes = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_bytes);
        builder.mode(tar::HeaderMode::Deterministic);
        for file in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(file.data.len() as u64);
            header.set_mode(0o644);
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            header.set_username("").map_err(|error| {
                Error::Invalid(format!("cannot normalise the tar header: {error}"))
            })?;
            header.set_groupname("").map_err(|error| {
                Error::Invalid(format!("cannot normalise the tar header: {error}"))
            })?;
            header.set_cksum();
            builder
                .append_data(&mut header, &file.path, file.data.as_slice())
                .map_err(|error| {
                    Error::Invalid(format!("cannot add {} to the pack: {error}", file.path))
                })?;
        }
        builder
            .finish()
            .map_err(|error| Error::Invalid(format!("cannot finish the pack: {error}")))?;
    }

    let mut encoder = flate2::GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), flate2::Compression::new(9));
    encoder
        .write_all(&tar_bytes)
        .map_err(|error| Error::Invalid(format!("cannot compress the pack: {error}")))?;
    encoder
        .finish()
        .map_err(|error| Error::Invalid(format!("cannot compress the pack: {error}")))
}

/// Write a file, reporting the path when it fails.
fn write_file(path: &Path, data: &[u8]) -> Result<(), Error> {
    std::fs::write(path, data).map_err(|error| Error::write(path.display().to_string(), error))
}

/// List the paths stored in a pack tarball, in storage order.
pub fn entries(bytes: &[u8]) -> Result<Vec<String>, Error> {
    let decoder = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    let mut paths = Vec::new();
    let entries = archive
        .entries()
        .map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
        let path = entry
            .path()
            .map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
        paths.push(path.to_string_lossy().into_owned());
    }
    Ok(paths)
}

/// Read one file of a pack tarball.
pub fn read_entry(bytes: &[u8], wanted: &str) -> Result<Vec<u8>, Error> {
    let decoder = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
    for entry in entries {
        let mut entry =
            entry.map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
        let path = entry
            .path()
            .map_err(|error| Error::Invalid(format!("cannot read the pack: {error}")))?;
        if path.to_string_lossy() == wanted {
            let mut data = Vec::new();
            std::io::copy(&mut entry, &mut data)
                .map_err(|error| Error::Invalid(format!("cannot read {wanted}: {error}")))?;
            return Ok(data);
        }
    }
    Err(Error::Invalid(format!("{wanted} is not in the pack")))
}

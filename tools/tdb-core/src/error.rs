//! Errors and violations shared by every tool of the catalogue.

use std::fmt;

use thiserror::Error;

/// Failure that stops a tool: a file that cannot be read, a schema that cannot
/// be used, an output that cannot be written.
#[derive(Debug, Error)]
pub enum Error {
    /// A file could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// Path that failed.
        path: String,
        /// Reason reported by the operating system.
        #[source]
        source: std::io::Error,
    },
    /// A file could not be written.
    #[error("cannot write {path}: {source}")]
    Write {
        /// Path that failed.
        path: String,
        /// Reason reported by the operating system.
        #[source]
        source: std::io::Error,
    },
    /// A YAML or JSON document could not be parsed.
    #[error("cannot parse {path}: {message}")]
    Parse {
        /// Path that failed.
        path: String,
        /// Reason reported by the parser.
        message: String,
    },
    /// A schema is not usable.
    #[error("schema {path} is not usable: {message}")]
    Schema {
        /// Schema that failed.
        path: String,
        /// What is wrong with it.
        message: String,
    },
    /// The licence policy is not usable.
    #[error("licence policy {path} is not usable: {message}")]
    Policy {
        /// Policy that failed.
        path: String,
        /// What is wrong with it.
        message: String,
    },
    /// Anything else that makes the request impossible to satisfy.
    #[error("{0}")]
    Invalid(String),
}

impl Error {
    /// Read error with its path.
    pub fn read(path: impl Into<String>, source: std::io::Error) -> Self {
        Self::Read {
            path: path.into(),
            source,
        }
    }

    /// Write error with its path.
    pub fn write(path: impl Into<String>, source: std::io::Error) -> Self {
        Self::Write {
            path: path.into(),
            source,
        }
    }

    /// Parse error with its path.
    pub fn parse(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Parse {
            path: path.into(),
            message: message.into(),
        }
    }
}

/// One problem found in the catalogue. A tool reports every violation it finds
/// instead of stopping at the first one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// Stable code of the check that failed, such as `licence.rejected`.
    pub code: &'static str,
    /// Path of the file the problem belongs to.
    pub path: String,
    /// What is wrong and what would be right.
    pub message: String,
}

impl Violation {
    /// Build a violation.
    pub fn new(code: &'static str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: [{}] {}", self.path, self.code, self.message)
    }
}

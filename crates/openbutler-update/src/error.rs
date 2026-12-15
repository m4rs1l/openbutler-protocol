//! Typed failures for the manifest update engine. Every refusal carries an
//! actionable sentence; transport-level detail stays in [`super::FetchError`].

use std::fmt;

/// Why an update operation refused.
#[derive(Debug, PartialEq, Eq)]
pub enum UpdateError {
    /// The detached signature did not verify under any trusted key.
    Signature(String),
    /// The manifest bytes failed schema or contract validation.
    Manifest(String),
    /// A bounded fetch failed.
    Fetch(crate::FetchError),
    /// An artifact did not match the size or hash the manifest declares.
    Integrity(String),
    /// An archive refused extraction.
    Archive(String),
    /// Journal persistence failed.
    Journal(String),
    /// A lifecycle or swap step failed during apply.
    Apply(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, format: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Signature(message) => write!(format, "manifest signature refused: {message}"),
            Self::Manifest(message) => write!(format, "manifest refused: {message}"),
            Self::Fetch(error) => write!(format, "fetch refused: {error}"),
            Self::Integrity(message) => write!(format, "integrity refused: {message}"),
            Self::Archive(message) => write!(format, "archive refused: {message}"),
            Self::Journal(message) => write!(format, "journal refused: {message}"),
            Self::Apply(message) => write!(format, "apply refused: {message}"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<crate::FetchError> for UpdateError {
    fn from(error: crate::FetchError) -> Self {
        Self::Fetch(error)
    }
}

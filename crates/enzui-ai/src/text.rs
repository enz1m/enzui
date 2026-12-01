//! Rewrite, proofread or summarize text with the installed local model.
use crate::{Client, Error, Options, Result, Results};

/// A supported Writing Tools operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Improve clarity and flow.
    Rewrite,
    /// Correct spelling, grammar and punctuation.
    Proofread,
    /// Summarize the main points.
    Summarize,
    /// Make the tone friendlier.
    Friendlier,
    /// Make the tone more formal.
    MoreFormal,
    /// Make the text more concise.
    Shorter,
}

impl Kind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Rewrite => "rewrite",
            Self::Proofread => "proofread",
            Self::Summarize => "summarize",
            Self::Friendlier => "friendlier",
            Self::MoreFormal => "more_formal",
            Self::Shorter => "shorter",
        }
    }
}

/// A completed transformation. Display the output as untrusted plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transformation {
    /// Transformed text.
    pub text: String,
    /// Local model id.
    pub model: String,
    /// Version of the task prompt.
    pub prompt_version: u32,
}

pub(crate) fn parse(results: Results) -> Result<Transformation> {
    let missing = || Error::Protocol("invalid Writing Tools result".into());
    Ok(Transformation {
        text: results.string("text").ok_or_else(missing)?,
        model: results.string("model").ok_or_else(missing)?,
        prompt_version: results.u32("prompt_version").ok_or_else(missing)?,
    })
}

/// Transforms text with default options over the session bus.
///
/// # Errors
/// Returns the request's error.
pub async fn transform(text: &str, kind: Kind) -> Result<Transformation> {
    Client::session()
        .await?
        .transform(text, kind, Options::new())
        .await?
        .result()
        .await
}

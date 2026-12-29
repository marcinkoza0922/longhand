//! Local validation of web destinations for Notes and Research.

use url::Url;

/// Each spelling must fit independently, in UTF-8 bytes.
pub const MAX_ADDRESS_BYTES: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("Enter a valid HTTP or HTTPS address without credentials.")]
    Invalid,
    #[error("The address exceeds 8,192 bytes.")]
    SuppliedTooLong,
    #[error("The browser URL exceeds 8,192 bytes after encoding.")]
    BrowserTooLong,
}

/// Keep the writer's spelling for editing and copying, and the parsed URL
/// for review and browser handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAddress {
    supplied: String,
    browser: Url,
}

impl WebAddress {
    /// Validate an exact destination, including one decoded from Markdown.
    pub fn parse(input: &str) -> Result<Self, AddressError> {
        if input.len() > MAX_ADDRESS_BYTES {
            return Err(AddressError::SuppliedTooLong);
        }
        if !valid_syntax(input) {
            return Err(AddressError::Invalid);
        }
        let browser = Url::parse(input).map_err(|_| AddressError::Invalid)?;
        if !browser.has_host() {
            return Err(AddressError::Invalid);
        }
        if browser.as_str().len() > MAX_ADDRESS_BYTES {
            return Err(AddressError::BrowserTooLong);
        }
        Ok(Self {
            supplied: input.to_owned(),
            browser,
        })
    }

    /// A form field or a single pasted value may have surrounding whitespace.
    pub fn parse_single(input: &str) -> Result<Self, AddressError> {
        Self::parse(input.trim())
    }

    pub(crate) fn into_url(self) -> Url {
        self.browser
    }

    pub fn supplied(&self) -> &str {
        &self.supplied
    }

    pub fn browser_url(&self) -> &str {
        self.browser.as_str()
    }

    /// The serialized ASCII host, including brackets around IPv6 literals.
    pub fn ascii_host(&self) -> &str {
        self.browser
            .host_str()
            .expect("validated HTTP URLs have a host")
    }
}

// Check the original text before the browser parser can repair separators,
// strip controls, or discard empty userinfo and ports.
fn valid_syntax(input: &str) -> bool {
    let Some((scheme, rest)) = input.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || authority.ends_with(':') {
        return false;
    }
    if input.chars().any(|ch| {
        ch.is_whitespace() || ch.is_control()
            || matches!(ch, '\\' | '<' | '>' | '"' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return false;
    }
    input.split('%').skip(1).all(|escape| {
        escape
            .as_bytes()
            .get(..2)
            .is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
    })
}

#[cfg(test)]
mod tests;

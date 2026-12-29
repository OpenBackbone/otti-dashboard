//! Read-only Otti client.
//!
//! Reads `/v1/graph` and `/v1/changes` with a read-scoped bearer token and
//! strong ETag conditional requests. Tokens are never logged or included in
//! errors.

pub mod wire;

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, IF_NONE_MATCH};
use reqwest::{Client, StatusCode};
use serde::de::DeserializeOwned;

use crate::constant::{
    BEARER_PREFIX, ERROR_BUILD_OTTI_HTTP_CLIENT, ERROR_DECODE_OTTI_JSON_PREFIX,
    ERROR_ENVIRONMENT_NOT_SET_SUFFIX, ERROR_FROM_SEPARATOR, ERROR_HTTP_GET_PREFIX,
    ERROR_NOT_MODIFIED_ETAG_MISMATCH_SUFFIX, ERROR_OTTI_FAILED_STATUS_END,
    ERROR_OTTI_FAILED_STATUS_PREFIX, ERROR_OTTI_FAILED_STATUS_SUFFIX, ERROR_OTTI_GET_FAILED_PREFIX,
    ERROR_OTTI_RESPONSE_PREFIX, ERROR_OTTI_URL_SCHEME_SUFFIX, ERROR_PROBLEM_CODE_DETAIL_SEPARATOR,
    ERROR_PROBLEM_TITLE_CODE_SEPARATOR, ERROR_READ_OTTI_JSON_PREFIX,
    ERROR_RESPONSE_MULTIPLE_ETAG_SUFFIX, ERROR_RESPONSE_NOT_STRONG_ETAG_SUFFIX,
    ERROR_RESPONSE_NO_ETAG_SUFFIX, ERROR_SNIPPET_MAX_CHARS, ERROR_UNSOLICITED_NOT_MODIFIED_SUFFIX,
    ETAG_HEADER, ETAG_OBS_TEXT_MIN, ETAG_QUOTE, ETAG_VISIBLE_CHARACTER, ETAG_VISIBLE_TEXT_MAX,
    ETAG_VISIBLE_TEXT_MIN, HTTP_ACCEPT_JSON, HTTP_TIMEOUT_SECONDS, HTTP_USER_AGENT,
    OTTI_CHANGES_PATH, OTTI_GRAPH_PATH, OTTI_READ_TOKEN_ENV, OTTI_URL_ENV, REDACTION_PLACEHOLDER,
    URL_HTTPS_PREFIX, URL_HTTP_PREFIX, WEAK_ETAG_PREFIXES,
};
use crate::get_trimmed_environment_value;
use crate::otti::wire::{Change, Graph, Problem};

/// Connection settings for the Otti read client.
#[derive(Clone, Default)]
pub struct Settings {
    /// Base URL of the Otti server, without a trailing slash.
    pub base_url: Option<String>,
    /// Read-scoped bearer token sent in the `Authorization` header.
    pub read_token: Option<String>,
}

impl fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("base_url", &self.base_url)
            .field(
                "read_token",
                &self.read_token.as_ref().map(|_| REDACTION_PLACEHOLDER),
            )
            .finish()
    }
}

impl Settings {
    /// Reads the Otti settings from the process environment.
    pub fn get_settings_from_env() -> Settings {
        Settings {
            base_url: get_trimmed_environment_value(OTTI_URL_ENV),
            read_token: get_trimmed_environment_value(OTTI_READ_TOKEN_ENV),
        }
    }
}

/// One conditional read response; `body` is `None` for `304 Not Modified`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fetched<T> {
    /// Strong `ETag` from the response, for the next `If-None-Match`.
    pub etag: Option<String>,
    /// Decoded body, or `None` when Otti answered `304 Not Modified`.
    pub body: Option<T>,
}

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// Read-only Otti endpoints the dashboard depends on.
pub trait OttiReader: Send + Sync {
    /// Reads `GET /v1/graph`, sending `If-None-Match` when `etag` is set.
    fn get_graph<'a>(&'a self, etag: Option<&'a str>) -> BoxFuture<'a, Fetched<Graph>>;

    /// Reads `GET /v1/changes`, sending `If-None-Match` when `etag` is set.
    fn get_changes<'a>(&'a self, etag: Option<&'a str>) -> BoxFuture<'a, Fetched<Vec<Change>>>;
}

/// HTTP client for Otti's read API.
pub struct OttiClient {
    http: Client,
    base_url: String,
    read_token: String,
}

impl fmt::Debug for OttiClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OttiClient")
            .field("base_url", &self.base_url)
            .field("read_token", &REDACTION_PLACEHOLDER)
            .finish_non_exhaustive()
    }
}

impl OttiClient {
    /// Builds a read-only Otti client from `settings`.
    pub fn build_client(settings: &Settings) -> Result<Self> {
        let base_url = settings
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .ok_or_else(|| anyhow!("{OTTI_URL_ENV}{ERROR_ENVIRONMENT_NOT_SET_SUFFIX}"))?
            .trim_end_matches('/')
            .to_owned();
        let read_token = settings
            .read_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or_else(|| anyhow!("{OTTI_READ_TOKEN_ENV}{ERROR_ENVIRONMENT_NOT_SET_SUFFIX}"))?
            .to_owned();
        if !(base_url.starts_with(URL_HTTP_PREFIX) || base_url.starts_with(URL_HTTPS_PREFIX)) {
            bail!("{OTTI_URL_ENV}{ERROR_OTTI_URL_SCHEME_SUFFIX}");
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
            .no_proxy()
            .user_agent(HTTP_USER_AGENT)
            .build()
            .context(ERROR_BUILD_OTTI_HTTP_CLIENT)?;
        Ok(Self {
            http,
            base_url,
            read_token,
        })
    }

    fn build_url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        etag: Option<&str>,
    ) -> Result<Fetched<T>> {
        match self.fetch_json_response(path, etag).await {
            Ok(fetched) => Ok(fetched),
            Err(error) => Err(self.redact_error(error)),
        }
    }

    /// Replaces the configured bearer token in a message, including when an
    /// upstream response reflects the Authorization header in a problem or
    /// error body.
    fn redact_text(&self, text: &str) -> String {
        if self.read_token.is_empty() {
            return text.to_owned();
        }
        text.replace(&self.read_token, REDACTION_PLACEHOLDER)
    }

    fn redact_error(&self, error: anyhow::Error) -> anyhow::Error {
        anyhow!(self.redact_text(&format!("{error:#}")))
    }

    async fn fetch_json_response<T: DeserializeOwned>(
        &self,
        path: &str,
        etag: Option<&str>,
    ) -> Result<Fetched<T>> {
        let url = self.build_url(path);
        let mut request = self
            .http
            .get(&url)
            .header(ACCEPT, HTTP_ACCEPT_JSON)
            .header(AUTHORIZATION, format!("{BEARER_PREFIX}{}", self.read_token));
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        let response = request.send().await.with_context(|| {
            format!(
                "{ERROR_HTTP_GET_PREFIX}{path}{ERROR_FROM_SEPARATOR}{}",
                self.base_url
            )
        })?;
        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            let etag = resolve_not_modified_etag(&response, path, etag)?;
            return Ok(Fetched {
                etag: Some(etag),
                body: None,
            });
        }
        if !status.is_success() {
            let body = response.bytes().await.unwrap_or_default();
            return Err(self.build_problem_error(path, status, &body));
        }
        let etag = extract_strong_etag(&response, path)?;
        let bytes = response
            .bytes()
            .await
            .with_context(|| format!("{ERROR_READ_OTTI_JSON_PREFIX}{path}"))?;
        let body: T = serde_json::from_slice(&bytes)
            .with_context(|| format!("{ERROR_DECODE_OTTI_JSON_PREFIX}{path}"))?;
        Ok(Fetched {
            etag: Some(etag),
            body: Some(body),
        })
    }

    fn build_problem_error(&self, path: &str, status: StatusCode, body: &[u8]) -> anyhow::Error {
        let redacted_text = self.redact_text(&String::from_utf8_lossy(body));
        if let Ok(problem) = serde_json::from_slice::<Problem>(body) {
            let title = self.redact_text(&problem.title);
            let code = self.redact_text(&problem.code);
            let detail = self.redact_text(&problem.detail);
            return anyhow!(
                "{ERROR_OTTI_GET_FAILED_PREFIX}{path}{ERROR_OTTI_FAILED_STATUS_PREFIX}{status}{ERROR_OTTI_FAILED_STATUS_SUFFIX}{title}{ERROR_PROBLEM_TITLE_CODE_SEPARATOR}{code}{ERROR_PROBLEM_CODE_DETAIL_SEPARATOR}{detail}"
            );
        }
        let snippet: String = redacted_text
            .chars()
            .take(ERROR_SNIPPET_MAX_CHARS)
            .collect();
        if snippet.trim().is_empty() {
            anyhow!(
                "{ERROR_OTTI_GET_FAILED_PREFIX}{path}{ERROR_OTTI_FAILED_STATUS_PREFIX}{status}{ERROR_OTTI_FAILED_STATUS_END}"
            )
        } else {
            anyhow!(
                "{ERROR_OTTI_GET_FAILED_PREFIX}{path}{ERROR_OTTI_FAILED_STATUS_PREFIX}{status}{ERROR_OTTI_FAILED_STATUS_SUFFIX}{}",
                snippet.trim()
            )
        }
    }
}

fn resolve_not_modified_etag(
    response: &reqwest::Response,
    path: &str,
    requested_etag: Option<&str>,
) -> Result<String> {
    let Some(requested_etag) = requested_etag else {
        bail!("{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_UNSOLICITED_NOT_MODIFIED_SUFFIX}");
    };
    let Some(value) = get_single_etag_header(response.headers(), path)? else {
        return Ok(requested_etag.to_owned());
    };
    let raw = decode_strong_etag(value, path)?;
    if raw != requested_etag {
        bail!("{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_NOT_MODIFIED_ETAG_MISMATCH_SUFFIX}");
    }
    Ok(raw)
}

fn get_single_etag_header<'a>(
    headers: &'a HeaderMap,
    path: &str,
) -> Result<Option<&'a HeaderValue>> {
    let mut values = headers.get_all(ETAG_HEADER).iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        bail!("{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_RESPONSE_MULTIPLE_ETAG_SUFFIX}");
    }
    Ok(Some(value))
}

fn decode_strong_etag(value: &HeaderValue, path: &str) -> Result<String> {
    let raw = std::str::from_utf8(value.as_bytes())
        .map(str::trim)
        .map_err(|error| {
            anyhow!(
                "{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_RESPONSE_NOT_STRONG_ETAG_SUFFIX}: {error}"
            )
        })?;
    validate_strong_etag(raw, path)
}

fn extract_strong_etag(response: &reqwest::Response, path: &str) -> Result<String> {
    let value = get_single_etag_header(response.headers(), path)?.ok_or_else(|| {
        anyhow!("{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_RESPONSE_NO_ETAG_SUFFIX}")
    })?;
    decode_strong_etag(value, path)
}

/// Validates an RFC 9110 strong ETag (a quoted opaque tag with valid `etagc` bytes).
pub fn validate_strong_etag(raw: &str, path: &str) -> Result<String> {
    let is_weak = WEAK_ETAG_PREFIXES
        .iter()
        .any(|prefix| raw.starts_with(prefix));
    let is_quoted = raw.starts_with(ETAG_QUOTE) && raw.ends_with(ETAG_QUOTE);
    let has_valid_characters = raw.len() >= 2
        && raw.as_bytes()[1..raw.len() - 1]
            .iter()
            .all(|byte| is_etag_character(*byte));
    if raw.is_empty() || is_weak || !is_quoted || !has_valid_characters {
        bail!("{ERROR_OTTI_RESPONSE_PREFIX}{path}{ERROR_RESPONSE_NOT_STRONG_ETAG_SUFFIX}");
    }
    Ok(raw.to_owned())
}

fn is_etag_character(byte: u8) -> bool {
    byte == ETAG_VISIBLE_CHARACTER
        || (ETAG_VISIBLE_TEXT_MIN..=ETAG_VISIBLE_TEXT_MAX).contains(&byte)
        || byte >= ETAG_OBS_TEXT_MIN
}

impl OttiReader for OttiClient {
    fn get_graph<'a>(
        &'a self,
        etag: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Fetched<Graph>>> + Send + 'a>> {
        Box::pin(async move { self.get_json(OTTI_GRAPH_PATH, etag).await })
    }

    fn get_changes<'a>(
        &'a self,
        etag: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Fetched<Vec<Change>>>> + Send + 'a>> {
        Box::pin(async move { self.get_json(OTTI_CHANGES_PATH, etag).await })
    }
}

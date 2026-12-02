use std::{fmt, time::Duration};

use bytes::Bytes;
use reqwest::StatusCode;
use serde::{Serialize, Serializer, ser::SerializeStruct};
use serde_json::Value;

/// A call that failed.
///
/// Its [`status`](Error::status) is the API's own for its refusals (4xx), as 404 for an unknown slug, with its words
/// in [`message`](Error::message) and its JSON answer in [`body`](Error::body). An API that fails or can't be reached
/// is a 502, one that doesn't answer within the timeout a 504. A command's error reaches the webview as
/// `{status, apiStatus, message, answer, retryAfter}`, `answer` the API's JSON to a 4xx, and the bindings throw it as a
/// `DatacircleError`.
#[derive(Debug)]
pub struct Error {
    status: StatusCode,
    api_status: Option<StatusCode>,
    message: String,
    body: Option<Bytes>,
    retry_after: Option<String>,
    source: Option<reqwest::Error>,
}

impl Error {
    /// The API's own 4xx, else 502 for an API that failed or wasn't reached, 504 past the timeout.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The API's status, `None` when it didn't answer.
    pub fn api_status(&self) -> Option<StatusCode> {
        self.api_status
    }

    /// The API's words for a 4xx, as `no API has the slug nope`, else what went wrong.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The API's JSON answer to a 4xx, as `{"error": ..., "slugs": [...]}` for an unknown API.
    pub fn body(&self) -> Option<&[u8]> {
        self.body.as_deref()
    }

    /// The API's `Retry-After` on a 429, in seconds.
    pub fn retry_after(&self) -> Option<&str> {
        self.retry_after.as_deref()
    }

    /// Whether the API didn't answer in time.
    pub fn is_timeout(&self) -> bool {
        self.status == StatusCode::GATEWAY_TIMEOUT
    }

    /// The API's JSON answer to a 4xx, as the webview gets it: `{"error": ..., "slugs": [...]}` for an unknown API.
    pub fn answer(&self) -> Option<Value> {
        let answer = serde_json::from_slice::<Value>(self.body.as_deref()?).ok()?;
        answer.is_object().then_some(answer)
    }

    pub(crate) fn refused(status: StatusCode, body: Bytes, retry_after: Option<String>) -> Self {
        let words = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|answer| answer.get("error")?.as_str().map(str::to_owned))
            .filter(|words| !words.is_empty());
        Self {
            status,
            api_status: Some(status),
            message: words.unwrap_or_else(|| status.to_string()),
            body: Some(body),
            retry_after: retry_after.filter(|_| status == StatusCode::TOO_MANY_REQUESTS),
            source: None,
        }
    }

    pub(crate) fn bad_gateway(message: String, api_status: Option<u16>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            api_status: api_status.and_then(|status| StatusCode::from_u16(status).ok()),
            message,
            body: None,
            retry_after: None,
            source: None,
        }
    }

    pub(crate) fn timeout(timeout: Duration) -> Self {
        Self {
            status: StatusCode::GATEWAY_TIMEOUT,
            message: format!("datacircle: no answer in {timeout:?}"),
            ..Self::bad_gateway(String::new(), None)
        }
    }

    pub(crate) fn unreachable(error: reqwest::Error) -> Self {
        let error = error.without_url();
        Self {
            status: if error.is_timeout() {
                StatusCode::GATEWAY_TIMEOUT
            } else {
                StatusCode::BAD_GATEWAY
            },
            message: format!("datacircle: {}", sources(&error)),
            source: Some(error),
            ..Self::bad_gateway(String::new(), None)
        }
    }
}

/// An error's words and its causes', as reqwest's own say little: "error sending request".
fn sources(error: &dyn std::error::Error) -> String {
    let mut words = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        words = format!("{words}: {error}");
        cause = error.source();
    }
    words
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("Error", 5)?;
        error.serialize_field("status", &self.status.as_u16())?;
        error.serialize_field("apiStatus", &self.api_status.map(|status| status.as_u16()))?;
        error.serialize_field("message", &self.message)?;
        error.serialize_field("answer", &self.answer())?;
        error.serialize_field("retryAfter", &self.retry_after)?;
        error.end()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_ref().map(|error| error as _)
    }
}

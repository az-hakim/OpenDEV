//! Minimal HTTP/1.1 request parser for the local webhook inspector.
//!
//! Only what webhook senders actually use is supported: request line, headers, and a
//! `Content-Length` body. Chunked transfer encoding is rejected.

use crate::models::HttpHeader;

/// Largest header section accepted before the request is rejected.
pub const MAX_HEADER_BYTES: usize = 64 * 1024;

/// Largest body accepted; larger requests get a 413 and are not stored.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// A fully received webhook request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWebhook {
    /// HTTP method in upper case.
    pub method: String,
    /// Request path including the query string.
    pub path: String,
    /// Request headers in arrival order.
    pub headers: Vec<HttpHeader>,
    /// Raw body bytes.
    pub body: Vec<u8>,
}

/// Result of a parse attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebhookParseOutcome {
    /// More bytes are needed; keep reading.
    NeedMore,
    /// A complete request was parsed.
    Complete(ParsedWebhook),
}

/// Parse error that should be answered with a 4xx status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookParseError {
    /// Header block or body exceeds the configured limits.
    TooLarge,
    /// Request line or a header line is malformed.
    Malformed,
    /// `Transfer-Encoding: chunked` is not supported.
    ChunkedNotSupported,
}

/// Try to parse a complete webhook request from the bytes received so far.
pub fn parse_webhook_request(raw: &[u8]) -> Result<WebhookParseOutcome, WebhookParseError> {
    let header_end = match raw.windows(4).position(|window| window == b"\r\n\r\n") {
        Some(position) => position + 4,
        None => {
            if raw.len() > MAX_HEADER_BYTES {
                return Err(WebhookParseError::TooLarge);
            }
            return Ok(WebhookParseOutcome::NeedMore);
        }
    };
    if header_end > MAX_HEADER_BYTES {
        return Err(WebhookParseError::TooLarge);
    }

    let head =
        std::str::from_utf8(&raw[..header_end - 4]).map_err(|_| WebhookParseError::Malformed)?;
    let mut lines = head.split("\r\n");

    let request_line = lines.next().ok_or(WebhookParseError::Malformed)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    if method.is_empty() || !path.starts_with('/') {
        return Err(WebhookParseError::Malformed);
    }

    let mut headers = Vec::new();
    let mut content_length = 0_usize;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(WebhookParseError::Malformed)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(WebhookParseError::Malformed);
        }
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            content_length = value.parse().map_err(|_| WebhookParseError::Malformed)?;
        }
        if name.eq_ignore_ascii_case("transfer-encoding") && value.eq_ignore_ascii_case("chunked") {
            return Err(WebhookParseError::ChunkedNotSupported);
        }
        headers.push(HttpHeader {
            name: name.to_string(),
            value: value.to_string(),
        });
    }

    if content_length > MAX_BODY_BYTES {
        return Err(WebhookParseError::TooLarge);
    }
    if raw.len() < header_end + content_length {
        return Ok(WebhookParseOutcome::NeedMore);
    }

    Ok(WebhookParseOutcome::Complete(ParsedWebhook {
        method: method.to_ascii_uppercase(),
        path: path.to_string(),
        headers,
        body: raw[header_end..header_end + content_length].to_vec(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headers_and_body_incrementally() {
        let request = b"POST /hooks/stripe?x=1 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 10\r\n\r\n{\"a\":true}";
        assert_eq!(
            parse_webhook_request(&request[..10]).expect("partial"),
            WebhookParseOutcome::NeedMore
        );
        let parsed = match parse_webhook_request(request).expect("parse") {
            WebhookParseOutcome::Complete(parsed) => parsed,
            WebhookParseOutcome::NeedMore => panic!("request should be complete"),
        };
        assert_eq!(parsed.method, "POST");
        assert_eq!(parsed.path, "/hooks/stripe?x=1");
        assert_eq!(parsed.body, b"{\"a\":true}");
        assert!(parsed
            .headers
            .iter()
            .any(|h| h.name == "Content-Type" && h.value == "application/json"));
    }

    #[test]
    fn waits_for_the_full_body() {
        let request = b"POST /hook HTTP/1.1\r\nContent-Length: 5\r\n\r\nabc";
        assert_eq!(
            parse_webhook_request(request).expect("partial"),
            WebhookParseOutcome::NeedMore
        );
    }

    #[test]
    fn rejects_malformed_and_oversized_requests() {
        assert_eq!(
            parse_webhook_request(b"NOT A REQUEST\r\n\r\n"),
            Err(WebhookParseError::Malformed)
        );
        assert_eq!(
            parse_webhook_request(b"GET / HTTP/1.1\r\nBadHeader\r\n\r\n"),
            Err(WebhookParseError::Malformed)
        );
        assert_eq!(
            parse_webhook_request(b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"),
            Err(WebhookParseError::ChunkedNotSupported)
        );
        let big = format!(
            "POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_BYTES + 1
        );
        assert_eq!(
            parse_webhook_request(big.as_bytes()),
            Err(WebhookParseError::TooLarge)
        );
    }

    #[test]
    fn get_requests_have_an_empty_body() {
        let parsed = match parse_webhook_request(b"GET /ping HTTP/1.1\r\n\r\n").expect("parse") {
            WebhookParseOutcome::Complete(parsed) => parsed,
            WebhookParseOutcome::NeedMore => panic!("request should be complete"),
        };
        assert_eq!(parsed.method, "GET");
        assert!(parsed.body.is_empty());
    }
}

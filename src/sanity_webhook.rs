// ported from @sanity/webhook npm package

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use warp::http::StatusCode;

type HmacSha256 = Hmac<Sha256>;
const MINIMUM_TIMESTAMP: u64 = 1_609_459_200_000;
pub const SIGNATURE_HEADER_NAME: &str = "sanity-webhook-signature";
const WEBHOOK_SECRET_ENV_VAR: &str = "SANITY_WEBHOOK_SECRET";

#[derive(Debug)]
enum WebhookSignatureErrorKind {
    Value,
    Format,
}

#[derive(Debug)]
pub struct WebhookSignatureError {
    kind: WebhookSignatureErrorKind,
    message: String,
}

impl WebhookSignatureError {
    fn value(message: impl Into<String>) -> Self {
        Self {
            kind: WebhookSignatureErrorKind::Value,
            message: message.into(),
        }
    }

    fn format(message: impl Into<String>) -> Self {
        Self {
            kind: WebhookSignatureErrorKind::Format,
            message: message.into(),
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self.kind {
            WebhookSignatureErrorKind::Value => StatusCode::UNAUTHORIZED,
            WebhookSignatureErrorKind::Format => StatusCode::BAD_REQUEST,
        }
    }

    pub fn into_message(self) -> String {
        self.message
    }
}

pub fn resolve_webhook_secret() -> String {
    match std::env::var(WEBHOOK_SECRET_ENV_VAR) {
        Ok(secret) => secret,
        Err(_) => {
            eprintln!("Missing {WEBHOOK_SECRET_ENV_VAR} env var, signature checks will fail");
            String::new()
        }
    }
}

fn decode_signature_header(
    signature_payload: &str,
) -> Result<(u64, String), WebhookSignatureError> {
    let trimmed = signature_payload.trim();
    if trimmed.is_empty() {
        return Err(WebhookSignatureError::format(
            "Missing or empty signature header",
        ));
    }

    let parts: Vec<&str> = trimmed
        .split([',', ' '])
        .filter(|part| !part.is_empty())
        .collect();

    if parts.len() != 2 || !parts[0].starts_with("t=") || !parts[1].starts_with("v1=") {
        return Err(WebhookSignatureError::format(
            "Invalid signature payload format",
        ));
    }

    let timestamp_raw = &parts[0][2..];
    let hashed_payload = &parts[1][3..];

    if timestamp_raw.is_empty()
        || !timestamp_raw
            .chars()
            .all(|character| character.is_ascii_digit())
        || hashed_payload.is_empty()
    {
        return Err(WebhookSignatureError::format(
            "Invalid signature payload format",
        ));
    }

    let timestamp = timestamp_raw
        .parse::<u64>()
        .map_err(|_| WebhookSignatureError::format("Invalid signature payload format"))?;

    Ok((timestamp, hashed_payload.to_string()))
}

fn create_hs256_signature(
    stringified_payload: &str,
    timestamp: u64,
    secret: &str,
) -> Result<String, WebhookSignatureError> {
    if secret.is_empty() {
        return Err(WebhookSignatureError::format("Invalid secret provided"));
    }
    if stringified_payload.is_empty() {
        return Err(WebhookSignatureError::format(
            "Can not create signature for empty payload",
        ));
    }
    if timestamp < MINIMUM_TIMESTAMP {
        return Err(WebhookSignatureError::format(
            "Invalid signature timestamp, must be a unix timestamp with millisecond precision",
        ));
    }

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| WebhookSignatureError::format("Invalid secret provided"))?;
    let signature_payload = format!("{timestamp}.{stringified_payload}");
    mac.update(signature_payload.as_bytes());
    let digest = mac.finalize().into_bytes();

    Ok(URL_SAFE_NO_PAD.encode(digest))
}

fn encode_signature_header(
    stringified_payload: &str,
    timestamp: u64,
    secret: &str,
) -> Result<String, WebhookSignatureError> {
    let signature = create_hs256_signature(stringified_payload, timestamp, secret)?;
    Ok(format!("t={timestamp},v1={signature}"))
}

fn assert_valid_signature(
    stringified_payload: &str,
    signature: &str,
    secret: &str,
) -> Result<(), WebhookSignatureError> {
    let (timestamp, _) = decode_signature_header(signature)?;
    let encoded = encode_signature_header(stringified_payload, timestamp, secret)?;

    if signature != encoded {
        return Err(WebhookSignatureError::value("Signature is invalid"));
    }

    Ok(())
}

pub fn assert_valid_request(
    payload: &str,
    signature_header: Option<&str>,
    secret: &str,
) -> Result<(), WebhookSignatureError> {
    let signature = signature_header
        .ok_or_else(|| WebhookSignatureError::value("Request contained no signature header"))?;

    assert_valid_signature(payload, signature, secret)
}

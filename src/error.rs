//! The interface's error shape: an HTTP status and `{"error":{"code":"E_…","message":"…"}}`,
//! and the request-body readers that turn malformed or oversize bodies into it.

use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{FromRequest, Request};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde_json::json;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> ApiError {
        ApiError {
            status,
            code,
            message: message.into(),
        }
    }
    pub fn form(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::BAD_REQUEST, "E_FORM", m)
    }
    pub fn auth(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::UNAUTHORIZED, "E_AUTH", m)
    }
    pub fn forbidden(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::FORBIDDEN, "E_FORBIDDEN", m)
    }
    pub fn not_found(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::NOT_FOUND, "E_NOT_FOUND", m)
    }
    pub fn too_large(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "E_TOO_LARGE", m)
    }
    pub fn rate(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::TOO_MANY_REQUESTS, "E_RATE", m)
    }
    pub fn server() -> ApiError {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "E_SERVER", "internal error")
    }
    /// A server-side failure the client may retry, with a message that names no internals.
    pub fn unavailable(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "E_SERVER", m)
    }
    /// The order's newest event is above the settled blocks: what was asked waits for them.
    pub fn settling() -> ApiError {
        ApiError::new(
            StatusCode::CONFLICT,
            "E_SETTLING",
            "the order's newest event has not settled yet; try again in a minute",
        )
    }
    /// The user name is somebody else's already.
    /// A seller key that was changed: only the key that followed it is taken.
    pub fn replaced(new: &str) -> ApiError {
        ApiError::new(
            StatusCode::FORBIDDEN,
            "E_REPLACED",
            format!("this address was changed in Eravon and is no longer used here; use the one that followed it, {new}"),
        )
    }

    /// A shop has said its one thing: the buyer answers next.
    pub fn wait(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::FORBIDDEN, "E_WAIT", m)
    }
    /// The two halves of one sign-in came from two networks (`wallet`).
    pub fn elsewhere() -> ApiError {
        ApiError::new(
            StatusCode::FORBIDDEN,
            "E_ELSEWHERE",
            "this was started on another network; finish it on the same one",
        )
    }
    /// As many as there is room for.
    pub fn full(m: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::CONFLICT, "E_FULL", m)
    }

    pub fn taken() -> ApiError {
        ApiError::new(StatusCode::CONFLICT, "E_TAKEN", "that user name is taken")
    }
    /// The address is an account here already.
    pub fn is_account() -> ApiError {
        ApiError::new(
            StatusCode::CONFLICT,
            "E_TAKEN",
            "this address is an account here already; sign in with it, or delete that account first",
        )
    }
    /// Too many wrong passwords in a row: the vault opens for nobody until the time given.
    pub fn locked(until: i64) -> ApiError {
        ApiError::new(
            StatusCode::LOCKED,
            "E_LOCKED",
            format!("too many wrong passwords; try again after {}", crate::db::iso(until)),
        )
    }
    pub fn timeout() -> ApiError {
        ApiError::unavailable("the request took too long")
    }
}

/// Internal failures are logged here and reach the client only as `E_SERVER`.
impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> ApiError {
        tracing::error!("{e:#}");
        ApiError::server()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> ApiError {
        ApiError::from(anyhow::Error::from(e))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({"error": {"code": self.code, "message": self.message}});
        (self.status, [(header::CONTENT_TYPE, "application/json")], body.to_string()).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Largest JSON request body.
pub const JSON_LIMIT: usize = 64 * 1024;
/// Largest body of a ranking request, which may list the ids to order.
pub const WIDE_JSON_LIMIT: usize = 1024 * 1024;
/// Largest image upload (spec: 8 MB a picture).
pub const IMAGE_LIMIT: usize = 8 * 1024 * 1024;

/// Read a body up to `limit` bytes. Chunked bodies are counted as they arrive, so a
/// missing or false Content-Length does not get around the limit.
async fn read_limited(mut body: Body, limit: usize) -> ApiResult<Bytes> {
    let mut buf = Vec::new();
    while let Some(frame) = std::future::poll_fn(|cx| std::pin::Pin::new(&mut body).poll_frame(cx)).await {
        let frame = frame.map_err(|_| ApiError::form("request body could not be read"))?;
        if let Ok(data) = frame.into_data() {
            if buf.len() + data.len() > limit {
                return Err(ApiError::too_large(format!("request body is larger than {limit} bytes")));
            }
            buf.extend_from_slice(&data);
        }
    }
    Ok(Bytes::from(buf))
}

fn content_type(h: &HeaderMap) -> String {
    h.get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or("").trim().to_ascii_lowercase())
        .unwrap_or_default()
}

/// A JSON request body: `Content-Type: application/json`, at most `JSON_LIMIT` bytes.
pub struct JsonBody<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;
    async fn from_request(req: Request, _: &S) -> ApiResult<Self> {
        if content_type(req.headers()) != "application/json" {
            return Err(ApiError::form("send JSON with Content-Type: application/json"));
        }
        let bytes = read_limited(req.into_body(), JSON_LIMIT).await?;
        serde_json::from_slice(&bytes)
            .map(JsonBody)
            .map_err(|e| ApiError::form(format!("bad request body: {e}")))
    }
}

/// A JSON request body that may name many item ids: at most `WIDE_JSON_LIMIT` bytes.
pub struct WideJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for WideJson<T> {
    type Rejection = ApiError;
    async fn from_request(req: Request, _: &S) -> ApiResult<Self> {
        if content_type(req.headers()) != "application/json" {
            return Err(ApiError::form("send JSON with Content-Type: application/json"));
        }
        let bytes = read_limited(req.into_body(), WIDE_JSON_LIMIT).await?;
        serde_json::from_slice(&bytes)
            .map(WideJson)
            .map_err(|e| ApiError::form(format!("bad request body: {e}")))
    }
}

/// Largest photograph handed in as the camera made it.
pub const PHOTO_LIMIT: usize = 24 * 1024 * 1024;

/// A photograph as it is, whatever type the sender says: at most `PHOTO_LIMIT` bytes.
pub struct PhotoBody(pub Bytes);

impl<S: Send + Sync> FromRequest<S> for PhotoBody {
    type Rejection = ApiError;
    async fn from_request(req: Request, _: &S) -> ApiResult<Self> {
        Ok(PhotoBody(read_limited(req.into_body(), PHOTO_LIMIT).await?))
    }
}

/// An image upload: the raw bytes and their declared media type, at most `IMAGE_LIMIT` bytes.
pub struct ImageBody {
    pub content_type: String,
    pub bytes: Bytes,
}

impl<S: Send + Sync> FromRequest<S> for ImageBody {
    type Rejection = ApiError;
    async fn from_request(req: Request, _: &S) -> ApiResult<Self> {
        let content_type = content_type(req.headers());
        let bytes = read_limited(req.into_body(), IMAGE_LIMIT).await?;
        Ok(ImageBody { content_type, bytes })
    }
}

use std::path::{Component, Path, PathBuf};

use axum::body::Body;
use axum::http::{HeaderValue, Method, Response, StatusCode, Uri, header};
use axum::response::IntoResponse;

use crate::error::ApiError;

pub async fn serve_static(root: PathBuf, method: Method, uri: Uri) -> Response<Body> {
    if method != Method::GET && method != Method::HEAD {
        return ApiError::not_found().into_response();
    }
    let Some(relative) = sanitize_path(uri.path()) else {
        return ApiError::not_found().into_response();
    };
    let head_only = method == Method::HEAD;
    let Ok(result) = tokio::task::spawn_blocking(move || read_file(&root, &relative)).await else {
        return ApiError::not_found().into_response();
    };
    let Some((bytes, content_type)) = result else {
        return ApiError::not_found().into_response();
    };
    let len = bytes.len();
    let body = if head_only {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, HeaderValue::from_static(content_type))
        .header(header::CONTENT_LENGTH, len)
        .header(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        )
        .body(body)
        .unwrap_or_else(|_| ApiError::not_found().into_response())
}

fn sanitize_path(raw: &str) -> Option<PathBuf> {
    if raw.contains('\\') || raw.contains('\0') {
        return None;
    }
    let trimmed = raw.trim_start_matches('/');
    if trimmed.is_empty() {
        return Some(PathBuf::from("index.html"));
    }
    if trimmed.starts_with("v1/") || trimmed == "v1" || trimmed == "healthz" {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in Path::new(trimmed).components() {
        match component {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    Some(clean)
}

fn read_file(root: &Path, relative: &Path) -> Option<(Vec<u8>, &'static str)> {
    let canonical_root = std::fs::canonicalize(root).ok()?;
    let candidate = std::fs::canonicalize(canonical_root.join(relative)).ok()?;
    if !candidate.starts_with(&canonical_root) || !candidate.is_file() {
        return None;
    }
    let bytes = std::fs::read(&candidate).ok()?;
    Some((bytes, content_type_for(&candidate)))
}

fn content_type_for(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

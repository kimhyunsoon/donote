// do 시리즈 앱들의 공통 사본(파일을 다루는 앱만) - 고칠 때 이 파일이 있는 앱에서 같이 고친다.
//
// @fastify/static 8 (send) 의 파일 응답: Accept-Ranges, Cache-Control, Last-Modified, ETag W/"<크기hex>-<mtime ms hex>",
// Content-Type(확장자), If-None-Match/If-Modified-Since → 304, 단일 Range → 206, 여러 구간은 200 전체.
// 없는 파일·폴더는 Fastify 404, '..' 는 403.
// 본문은 파일을 조금씩 읽는 스트림이라 큰 파일도 메모리에 올리지 않는다.
use std::io::SeekFrom;
use std::path::Path;
use std::time::UNIX_EPOCH;

use axum::body::Body;
use axum::http::Method;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use super::app::{Reply, Req};

/// 한 번에 읽는 크기
const CHUNK: usize = 64 * 1024;

pub enum Served {
    File(Reply),
    NotFound,
}

fn mime(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("heic") => "image/heic",
        Some("heif") => "image/heif",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn http_date(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.format("%a, %d %b %Y %H:%M:%S GMT").to_string())
        .unwrap_or_default()
}

/// root 아래 rel 파일 응답. rel 은 이미 퍼센트 디코딩된 와일드카드 부분
pub async fn serve(req: &Req, root: &Path, rel: &str, cache_control: &str) -> Served {
    if rel.split('/').any(|seg| seg == "..") {
        return Served::File(Reply::json(
            403,
            json!({ "statusCode": 403, "error": "Forbidden", "message": "Forbidden" }),
        ));
    }
    if rel.is_empty() || rel.ends_with('/') || rel.contains('\0') {
        return Served::NotFound;
    }
    let path = root.join(rel);
    // 연 파일에서 크기를 읽어 그 사이에 바뀌어도 길이와 본문이 어긋나지 않게 한다
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return Served::NotFound;
    };
    let Ok(meta) = file.metadata().await else {
        return Served::NotFound;
    };
    if !meta.is_file() {
        return Served::NotFound;
    }
    let size = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let etag = format!("W/\"{:x}-{:x}\"", size, mtime_ms);
    let last_modified = http_date(mtime_ms / 1000);
    let base = |r: Reply| {
        r.header("accept-ranges", "bytes")
            .header("cache-control", cache_control)
            .header("last-modified", &last_modified)
            .header("etag", &etag)
    };
    // 조건부 요청
    let inm = req.header("if-none-match");
    let not_modified = match inm {
        Some(v) => {
            v.trim() == "*"
                || v.split(',')
                    .any(|t| t.trim().trim_start_matches("W/") == etag.trim_start_matches("W/"))
        }
        None => req
            .header("if-modified-since")
            .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
            .is_some_and(|ims| mtime_ms / 1000 <= ims.timestamp()),
    };
    if not_modified {
        return Served::File(base(Reply::empty(304)));
    }
    let ty = mime(rel);
    let head = req.method == Method::HEAD;
    if let Some(range) = req.header("range").and_then(|r| r.strip_prefix("bytes="))
        && !range.contains(',')
    {
        let (a, b) = range.split_once('-').unwrap_or(("", ""));
        let (start, end) = match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) {
            (Some(s), Some(e)) => (s, e.min(size.saturating_sub(1))),
            (Some(s), None) => (s, size.saturating_sub(1)),
            (None, Some(n)) => (size.saturating_sub(n), size.saturating_sub(1)),
            _ => (1, 0),
        };
        if start > end || start >= size {
            return Served::File(
                base(Reply::empty(416)).header("content-range", &format!("bytes */{size}")),
            );
        }
        let len = end - start + 1;
        let body = if head {
            Body::empty()
        } else {
            if file.seek(SeekFrom::Start(start)).await.is_err() {
                return Served::NotFound;
            }
            Body::from_stream(ReaderStream::with_capacity(file.take(len), CHUNK))
        };
        return Served::File(
            base(Reply::stream(206, ty, len, body))
                .header("content-range", &format!("bytes {start}-{end}/{size}")),
        );
    }
    let body = if head {
        Body::empty()
    } else {
        Body::from_stream(ReaderStream::with_capacity(file.take(size), CHUNK))
    };
    Served::File(base(Reply::stream(200, ty, size, body)))
}

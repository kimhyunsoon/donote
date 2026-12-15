//! 외부 AI 가 넣는 첨부 파일. 주소로 가져오기와 일회용 올리기 주소
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{Url, redirect};
use serde_json::{Value, json};

use crate::core::app::{HResult, Reply, Req};
use crate::core::multipart::{self, Limits};
use crate::files;
use crate::mcp::keys::Key;
use crate::mcp::pages::{Fail, Out, fail};

/// 가져오기에 쓰는 시간
const FETCH_TIME: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 3;
/// 올리기 주소가 살아 있는 시간
const TICKET_TIME: Duration = Duration::from_secs(600);
/// 화면에 처음 보일 이미지 너비
const THUMB_MAX: i64 = 720;
/// 도구 인자에 서버가 넣는 주소 앞부분
pub const ORIGIN_ARG: &str = "_origin";

const LIMITS: Limits = Limits {
    file_size: files::MAX_SIZE,
    files: Some(1),
};

struct Ticket {
    user: i64,
    key: i64,
    name: Option<String>,
    until: Instant,
}

static TICKETS: LazyLock<Mutex<HashMap<String, Ticket>>> = LazyLock::new(Default::default);

/// 사설, 루프백, 링크 로컬, 예약 대역이 아닌 주소
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return public_v4(v4);
            }
            let s = v6.segments();
            !(v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || s[..6].iter().all(|&x| x == 0)
                || s[0] == 0x2002
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x64 && s[1] == 0xff9b)
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                || v6 == Ipv6Addr::UNSPECIFIED)
        }
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b))
        || a >= 240)
}

/// 이름을 풀어 공인 주소만 넘긴다
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| is_public(a.ip()))
                .collect();
            if found.is_empty() {
                return Err("공인 주소가 아니에요".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// http, https 의 기본 포트이고 IP 로 적었으면 공인 주소
fn allowed(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") || url.port().is_some() {
        return false;
    }
    let Some(host) = url.host_str().filter(|h| !h.is_empty()) else {
        return false;
    };
    match host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        Ok(ip) => is_public(ip),
        Err(_) => true,
    }
}

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .no_proxy()
            .dns_resolver(Arc::new(PublicOnly))
            .timeout(FETCH_TIME)
            .user_agent(concat!("donote/", env!("CARGO_PKG_VERSION")))
            .redirect(redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= MAX_REDIRECTS {
                    attempt.error("넘겨주기가 너무 많아요")
                } else if allowed(attempt.url()) {
                    attempt.follow()
                } else {
                    attempt.error("받을 수 없는 주소로 넘겨줘요")
                }
            }))
            .build()
            .expect("reqwest client")
    })
}

/// 주소의 내용과 마지막 경로 조각
async fn fetch(raw: &str) -> Result<(Vec<u8>, String), String> {
    let url = Url::parse(raw.trim()).map_err(|_| "주소 모양이 아니에요".to_string())?;
    if !allowed(&url) {
        return Err("http 나 https 의 공개 주소만 받을 수 있어요".into());
    }
    let mut res = client()
        .get(url.clone())
        .send()
        .await
        .map_err(|e| format!("받지 못했어요: {}", root_cause(&e)))?;
    if !res.status().is_success() {
        return Err(format!("받지 못했어요: 응답 {}", res.status().as_u16()));
    }
    if res
        .content_length()
        .is_some_and(|n| n > files::MAX_SIZE as u64)
    {
        return Err(too_large());
    }
    let mut data = Vec::new();
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|e| format!("받다가 끊겼어요: {}", root_cause(&e)))?
    {
        if data.len() + chunk.len() > files::MAX_SIZE {
            return Err(too_large());
        }
        data.extend_from_slice(&chunk);
    }
    let last = res
        .url()
        .path_segments()
        .and_then(|mut s| s.next_back().map(String::from))
        .unwrap_or_default();
    let name = percent_encoding::percent_decode_str(&last)
        .decode_utf8_lossy()
        .into_owned();
    Ok((data, name))
}

fn root_cause(e: &dyn std::error::Error) -> String {
    let mut cur = e;
    while let Some(next) = cur.source() {
        cur = next;
    }
    cur.to_string()
}

fn too_large() -> String {
    format!(
        "{}MB 를 넘는 파일은 받을 수 없어요",
        files::MAX_SIZE / 1024 / 1024
    )
}

/// 저장한 파일과 페이지에 넣을 블럭
fn saved(file: Value) -> Value {
    let id = file["id"].clone();
    let block = match file["width"].as_i64() {
        Some(w) => json!({ "t": "file", "file": id, "as": "thumb", "w": w.clamp(48, THUMB_MAX) }),
        None => json!({ "t": "file", "file": id, "as": "file" }),
    };
    json!({
        "file": file,
        "block": block,
        "note": "블럭은 pages_edit 의 insert 로 넣는다. 어느 페이지에도 넣지 않은 파일은 7일 뒤 지워진다"
    })
}

fn name_arg(args: &Value) -> Option<String> {
    args.get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// pages_import: 주소의 이미지나 PDF 를 받아 첨부 파일로 저장한다
pub fn import(_key: &Key, args: &Value) -> Out {
    let url = args
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| fail("url 에 받을 주소를 적어 주세요"))?;
    let got = tokio::runtime::Handle::current().block_on(fetch(url));
    let (data, last) = got.map_err(fail)?;
    if data.is_empty() {
        return Err(fail("빈 파일이에요"));
    }
    let mime = files::sniff(&data);
    if !files::is_image(mime) && mime != "application/pdf" {
        return Err(fail(
            "이미지(jpeg, png, gif, webp)나 PDF 만 받아요. 웹 페이지 주소가 아니라 파일 주소를 적어 주세요",
        ));
    }
    let name = name_arg(args).unwrap_or(last);
    let file = files::save(&name, &data).map_err(|e| Fail::Internal(e.into()))?;
    Ok(saved(file))
}

fn new_token() -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut out = String::new();
    while out.len() < 32 {
        let mut buf = [0u8; 48];
        rand::fill(&mut buf);
        // 248 = 62 * 4. 그 위를 버려야 글자마다 같은 확률이다
        for b in buf.iter().filter(|b| **b < 248) {
            if out.len() == 32 {
                break;
            }
            out.push(CHARS[(*b % 62) as usize] as char);
        }
    }
    out
}

/// pages_upload: 로컬 파일을 올릴 일회용 주소를 준다
pub fn upload(key: &Key, args: &Value) -> Out {
    let origin = args
        .get(ORIGIN_ARG)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim_end_matches('/')
        .to_string();
    let token = new_token();
    let now = Instant::now();
    {
        let mut tickets = TICKETS.lock().unwrap_or_else(|e| e.into_inner());
        tickets.retain(|_, t| t.until > now);
        tickets.insert(
            token.clone(),
            Ticket {
                user: key.user_id,
                key: key.id,
                name: name_arg(args),
                until: now + TICKET_TIME,
            },
        );
    }
    let url = format!("{origin}/api/mcp/upload/{token}");
    Ok(json!({
        "url": url,
        "expires_in": TICKET_TIME.as_secs(),
        "how": format!("curl -sS -F 'file=@<파일 경로>' {url}"),
        "note": format!(
            "한 번만 쓸 수 있고 {}분 뒤 사라진다. 응답의 block 을 pages_edit 의 insert 로 넣는다. 어느 페이지에도 넣지 않은 파일은 7일 뒤 지워진다",
            TICKET_TIME.as_secs() / 60
        )
    }))
}

/// 올리기 주소가 살아 있는지 본다
pub fn ticket_ok(req: &Req) -> Option<Reply> {
    let tickets = TICKETS.lock().unwrap_or_else(|e| e.into_inner());
    match tickets.get(req.param("token")) {
        Some(t) if t.until > Instant::now() => None,
        _ => Some(Reply::error(404, "not_found")),
    }
}

/// 올리기 주소로 온 파일 하나 (multipart, 필드명 file)
pub async fn receive(req: Req) -> HResult {
    let ticket = {
        let mut tickets = TICKETS.lock().unwrap_or_else(|e| e.into_inner());
        tickets.remove(req.param("token"))
    };
    let Some(ticket) = ticket.filter(|t| t.until > Instant::now()) else {
        return Ok(Reply::error(404, "not_found"));
    };
    let parts = multipart::parts(&req, &LIMITS, true).await?;
    let Some(part) = parts
        .into_iter()
        .find(|p| p.is_file() && p.fieldname == "file")
    else {
        return Ok(Reply::error(400, "file_required"));
    };
    if part.too_large {
        return Ok(Reply::error(413, "file_too_large"));
    }
    if part.data.is_empty() {
        return Ok(Reply::error(400, "file_empty"));
    }
    let name = ticket
        .name
        .clone()
        .unwrap_or_else(|| part.filename.clone().unwrap_or_default());
    let data = part.data;
    let file = crate::blocking::blocking(move || Ok(files::save(&name, &data)?))
        .await
        .map_err(|e| crate::core::app::AppError::internal(e.to_string()))?;
    tracing::info!(
        "mcp upload key={} user={} file={}",
        ticket.key,
        ticket.user,
        file["id"].as_str().unwrap_or("-")
    );
    Ok(Reply::json(201, saved(file)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_addresses() {
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111", "151.101.1.69"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.0.10",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.1.2.3",
            "::127.0.0.1",
            "::a9fe:a9fe",
            "2002:7f00:1::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn allowed_urls() {
        let ok = |s: &str| allowed(&Url::parse(s).unwrap());
        assert!(ok("https://example.com/a.png"));
        assert!(ok("http://example.com/a.png"));
        assert!(!ok("https://example.com:8443/a.png"));
        assert!(!ok("ftp://example.com/a.png"));
        assert!(!ok("file:///etc/passwd"));
        assert!(!ok("http://127.0.0.1/a.png"));
        assert!(!ok("http://[::1]/a.png"));
        assert!(!ok("http://169.254.169.254/latest/meta-data"));
    }

    #[test]
    fn tokens() {
        let a = new_token();
        assert_eq!(a.len(), 32);
        assert_ne!(a, new_token());
    }
}

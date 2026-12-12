//! Pensieve: 계정마다 외부 AI 가 읽고 쓰는 기억. 사람은 화면에서 열람만 한다.
//! 페이지 저장소와 따로 DB 에 두고, 모든 질의는 키 주인의 것만 본다
pub mod body;
pub mod fields;
pub mod reads;
pub mod secret;
pub mod store;

use chrono::{Days, NaiveDate, Utc};

use crate::core::dates::TZ;

pub const KINDS: [&str; 6] = ["rule", "case", "alert", "project", "tech", "chore"];
pub const AREAS: [&str; 5] = ["dev", "ops", "tools", "work", "life"];
pub const SOURCES: [&str; 6] = ["conversation", "slack", "page", "web", "repo", "user"];
pub const BASES: [&str; 2] = ["user", "ai"];

/// 저장하는 상태. `overdue` 는 저장하지 않고 읽을 때 기한으로 정한다
pub const VALID: &str = "valid";
pub const RETIRED: &str = "retired";
pub const SUPERSEDED: &str = "superseded";
pub const OVERDUE: &str = "overdue";

/// 기한을 정할 수 있는 가장 먼 날
pub const MAX_DUE_DAYS: u64 = 730;

pub fn subtypes(kind: &str) -> &'static [&'static str] {
    match kind {
        "rule" => &["must", "default"],
        "case" => &["fix", "howto", "decision"],
        "alert" => &["open", "closed"],
        "tech" => &["stack", "login", "secret", "integration", "pattern"],
        _ => &[],
    }
}

/// 새로 쓸 때와 기한을 늘릴 때의 기본 검토 기한
pub fn review_days(kind: &str) -> u64 {
    match kind {
        "case" => 90,
        "alert" => 30,
        "chore" => 60,
        _ => 180,
    }
}

pub fn today() -> NaiveDate {
    Utc::now().with_timezone(&TZ).date_naive()
}

pub fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

pub fn after_days(from: NaiveDate, days: u64) -> String {
    from.checked_add_days(Days::new(days))
        .unwrap_or(from)
        .format("%Y-%m-%d")
        .to_string()
}

/// 한국 시각 `YYYY-MM-DDTHH:MM:SS`
pub fn now() -> String {
    Utc::now()
        .with_timezone(&TZ)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

/// 보이는 상태. 기한이 지난 유효한 기억은 `overdue`
pub fn shown_status(status: &str, review_due: &str, today: NaiveDate) -> &'static str {
    match status {
        RETIRED => RETIRED,
        SUPERSEDED => SUPERSEDED,
        _ if day(review_due).is_some_and(|d| d < today) => OVERDUE,
        _ => VALID,
    }
}

/// 관계 이름과 뜻. 안내와 오류 문장에 쓴다
pub const RELS: [(&str, &str); 10] = [
    (
        "uses",
        "project -> tech. 프로젝트가 쓰는 스택, 로그인, 비밀 관리, 외부 연동",
    ),
    (
        "has_pattern",
        "project -> tech(pattern). 프로젝트에서 확인된 위험 패턴",
    ),
    ("matches", "alert -> tech. 경보가 해당하는 패턴이나 기술"),
    ("found_in", "alert -> project. 처음 발견된 곳"),
    (
        "affects",
        "alert -> project. 영향 판단이 끝난 곳. props.fixed(true, false)로 고쳤는지 적는다",
    ),
    ("follows", "project -> rule. 프로젝트가 따르는 규칙"),
    (
        "applies_to",
        "rule, case, chore -> project. 그 프로젝트에만 해당",
    ),
    ("proposes", "alert -> rule. 재발 방지 규칙"),
    (
        "supersedes",
        "새 것 -> 옛 것(같은 종류). pensieve_retire 의 superseded_by 로만 만든다",
    ),
    ("related", "rule, case, chore 사이. 같은 주제"),
];

/// 관계의 양 끝(종류, 세부)이 허용 조합인지. 아니면 고칠 수 있는 문장
pub fn allowed(rel: &str, src: (&str, &str), dst: (&str, &str)) -> Result<(), String> {
    let (sk, ss) = src;
    let (dk, ds) = dst;
    let ok = match rel {
        "uses" => sk == "project" && dk == "tech",
        "has_pattern" => sk == "project" && dk == "tech" && ds == "pattern",
        "matches" => sk == "alert" && dk == "tech",
        "found_in" | "affects" => sk == "alert" && dk == "project",
        "follows" => sk == "project" && dk == "rule",
        "applies_to" => matches!(sk, "rule" | "case" | "chore") && dk == "project",
        "proposes" => sk == "alert" && dk == "rule",
        "supersedes" => sk == dk,
        "related" => {
            let near = |k: &str| matches!(k, "rule" | "case" | "chore");
            near(sk) && near(dk)
        }
        _ => {
            let names: Vec<&str> = RELS.iter().map(|r| r.0).collect();
            return Err(format!(
                "rel {rel} 은 없는 관계예요. {} 중 하나를 써 주세요",
                names.join(", ")
            ));
        }
    };
    if ok {
        return Ok(());
    }
    let meaning = RELS.iter().find(|r| r.0 == rel).map_or("", |r| r.1);
    let show = |k: &str, s: &str| {
        if s.is_empty() {
            k.to_string()
        } else {
            format!("{k}({s})")
        }
    };
    Err(format!(
        "{} -{rel}-> {} 는 허용되지 않아요. {rel} 은 {meaning}",
        show(sk, ss),
        show(dk, ds)
    ))
}

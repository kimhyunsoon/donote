//! 외부 AI 의 Pensieve 도구. 키 오너의 기억과 전체 기억을 읽고, 전체 기억 쓰기는 오너가 아니면 제안이 된다
use std::time::Instant;

use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::core::db;
use crate::mcp::keys::{self, Key, Scope};
use crate::mcp::pages::{Fail, Out};
use crate::mcp::upload;
use crate::pensieve::reads::{self, Read};
use crate::pensieve::recall;
use crate::pensieve::store::{self, Error, Who};
use crate::pensieve::{AREAS, KINDS, today};

const GUIDE: &str = include_str!("pensieve_guide.md");
const WRITE_GUIDE: &str = include_str!("pensieve_write.md");

fn fail(e: Error) -> Fail {
    match e {
        Error::Bad(why) => Fail::Tool(why, None),
        Error::Changed(why, now) => Fail::Tool(why, Some(json!({ "now": now }))),
        Error::Db(e) => Fail::Internal(e.to_string().into()),
    }
}

/// 연결 하나를 잡고 키 오너로 부른다. 연결을 기다린 시간과 쥔 시간을 남긴다
fn with(
    key: &Key,
    tool: &'static str,
    f: impl FnOnce(&Connection, Who, NaiveDate) -> store::Result<Value>,
) -> Out {
    let who = Who {
        user: key.user_id,
        key: Some(key.id),
    };
    let asked = Instant::now();
    let c = db::conn();
    let got = Instant::now();
    let out = f(&c, who, today()).map_err(fail);
    reads::waited(&c, tool, got - asked, got.elapsed());
    out
}

/// 안내 글, Pensieve 안의 규칙, 전역 규칙, 작업 폴더의 프로젝트. `brief` 면 시작 훅이 그대로 낼 글 하나,
/// `topic` 이 `write` 면 쓰기 안내와 쓰기 쪽 안의 규칙. 칸과 관계 안내는 쓸 때만 읽게 해 시작을 줄인다
pub fn guide(key: &Key, args: &Value) -> Out {
    match args.get("topic") {
        None | Some(Value::Null) => {}
        Some(t) if t == store::PHASE_WRITE => return write_guide(key),
        Some(_) => {
            return Err(Fail::Tool(
                "topic 은 write 만 있어요. 전체 안내는 topic 없이 불러 주세요".into(),
                None,
            ));
        }
    }
    let cwd = args
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty());
    let brief = args.get("brief").and_then(Value::as_bool).unwrap_or(false);
    let writable = key.allows(Scope::PensieveWrite);
    with(key, "pensieve_guide", |c, who, today| {
        let rules = store::house_rules(c, who, today)?;
        let mut start = store::start(c, who, cwd, today)?;
        reads::record(
            c,
            who,
            &Read {
                tool: "pensieve_guide",
                args: reads::picked(args, &["cwd", "brief"]),
                words: 0,
                ids: start_ids(&rules, &start),
                total: None,
                full: None,
            },
        );
        if start["setup"] == "offer" && !writable {
            start["setup"] = json!("offer_read");
        }
        let day = today.format("%Y-%m-%d").to_string();
        if brief {
            return Ok(json!({
                "today": day,
                "text": store::start_text(&rules, &start, cwd, today),
            }));
        }
        let (global, global_more) = capped(&start["global"], GUIDE_GLOBAL_MAX);
        let mut v = json!({
            "guide": GUIDE.replace("{company}", &store::company(c)?),
            "today": day,
            "kinds": KINDS,
            "areas": AREAS,
            "rules": rules,
            "global": global,
            "overdue": start["overdue"],
            "overdue_facts": start["overdue_facts"],
            "expired": start["expired"],
            "overdue_ask": start["overdue_ask"],
            "improve": start["improve"],
            "improve_ripe": start["improve_ripe"],
            "rejected": start["rejected"],
        });
        if start["teams"].as_array().is_some_and(|t| !t.is_empty()) {
            v["teams"] = start["teams"].clone();
        }
        if start["other_teams"]
            .as_array()
            .is_some_and(|t| !t.is_empty())
        {
            v["other_teams"] = start["other_teams"].clone();
        }
        if global_more > 0 {
            v["global_more"] = json!(global_more);
        }
        if cwd.is_some() {
            let mut projects = start["projects"].clone();
            for p in projects.as_array_mut().into_iter().flatten() {
                let (items, more) = capped(&p["items"], GUIDE_ITEMS_MAX);
                p["items"] = items;
                if more > 0 {
                    p["more"] = json!(more);
                }
            }
            v["projects"] = projects;
        }
        if let Some(text) = store::setup_text(start["setup"].as_str()) {
            v["setup"] = json!(text);
        }
        Ok(v)
    })
}

/// 전체 안내에 싣는 전역 규칙과 프로젝트마다의 항목 수. 시작 묶음과 같은 순서로 앞의 것을 싣는다
const GUIDE_GLOBAL_MAX: usize = 40;
const GUIDE_ITEMS_MAX: usize = 30;

/// 목록의 앞 `max` 개와 남은 수
fn capped(list: &Value, max: usize) -> (Value, usize) {
    let all = list.as_array().cloned().unwrap_or_default();
    let more = all.len().saturating_sub(max);
    let kept: Vec<Value> = all.into_iter().take(max).collect();
    (json!(kept), more)
}

/// 시작 묶음에 실린 기억: 안의 규칙, 전역 규칙, 맞은 프로젝트와 그 안의 것
fn start_ids(rules: &[Value], start: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |v: &Value| {
        if let Some(id) = v["id"].as_str() {
            out.push(id.to_string());
        }
    };
    rules.iter().for_each(&mut add);
    let list = |k: &str| start[k].as_array().cloned().unwrap_or_default();
    list("global").iter().for_each(&mut add);
    for p in list("projects") {
        add(&p);
        p["items"]
            .as_array()
            .into_iter()
            .flatten()
            .for_each(&mut add);
    }
    out
}

fn write_guide(key: &Key) -> Out {
    with(key, "pensieve_guide", |c, who, today| {
        let rules: Vec<Value> = store::house_rules(c, who, today)?
            .into_iter()
            .filter(|r| r["phase"] == store::PHASE_WRITE)
            .collect();
        let ids = rules
            .iter()
            .filter_map(|r| r["id"].as_str().map(String::from))
            .collect();
        reads::record(
            c,
            who,
            &Read {
                tool: "pensieve_guide",
                args: json!({ "topic": store::PHASE_WRITE }),
                words: 0,
                ids,
                total: None,
                full: None,
            },
        );
        Ok(json!({
            "guide": WRITE_GUIDE,
            "today": today.format("%Y-%m-%d").to_string(),
            "kinds": KINDS,
            "areas": AREAS,
            "rules": rules,
        }))
    })
}

const COMPACT_HEAD: &str =
    "대화가 압축되어 Pensieve 시작 묶음을 다시 싣는다. 처음에 읽은 것과 같으면 그대로 따른다.";

const OPEN_HEAD: &str = "세션을 열며 실은 Pensieve 시작 묶음이다. pensieve_guide(brief) 와 같은 글이니 다시 부르지 않고 이것으로 갈음한다.";

/// 세션 시작에 시작 묶음을 실을 때 앞에 붙일 머리글. 싣지 않으면 None.
/// 압축 뒤에는 늘 싣는다. 새로 열거나 비운 세션은 기기가 실행 환경(entry)을 알리고 사람이 쓰는 세션일 때만 싣는다.
/// claude -p 와 SDK 는 일괄 호출의 결과에 규칙이 섞이므로, 이어 가거나 갈라진 세션은 앞 대화에 묶음이 있으므로 싣지 않는다
fn start_head(input: &Value) -> Option<&'static str> {
    match input["source"].as_str()? {
        "compact" => Some(COMPACT_HEAD),
        "startup" | "clear" => {
            let entry = input["entry"].as_str().filter(|x| !x.is_empty())?;
            let headless = entry.starts_with("sdk") || input["attended"] == "0";
            (!headless).then_some(OPEN_HEAD)
        }
        _ => None,
    }
}

/// 훅이 할 일이 없을 때의 출력
fn quiet() -> Out {
    Ok(json!({}))
}

fn hook_output(event: &str, text: String) -> Value {
    json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } })
}

/// Claude Code 훅. 입력은 훅이 받은 JSON 이고 돌려주는 것은 훅 출력 JSON 이다.
/// Bash 가 실패하거나 출력에 오류 모양이 있으면 맞는 기억의 제목을, 세션을 열거나 압축한 뒤에는 시작 묶음을 준다.
/// 읽기 기록에는 명령과 오류 글을 남기지 않고 hook_ 도구 이름으로 따로 남긴다
pub fn hook(key: &Key, input: &Value) -> Out {
    let event = input["hook_event_name"].as_str().unwrap_or("");
    let session = format!("{}:{}", key.id, input["session_id"].as_str().unwrap_or(""));
    match event {
        "SessionStart" => {
            recall::forget_session(&session);
            // 기기가 알린 작업 폴더의 원격 저장소는 시작 묶음이 프로젝트를 고르는 데 쓴다
            if let Some(dir) = input["dir"].as_str() {
                let c = db::conn();
                if let Err(Error::Db(e)) =
                    store::remember_dir(&c, key.user_id, dir, input["repo"].as_str().unwrap_or(""))
                {
                    tracing::warn!("pensieve dir: {e}");
                }
            }
            let Some(head) = start_head(input) else {
                return quiet();
            };
            let cwd = input["cwd"].as_str().filter(|x| !x.is_empty());
            with(key, "hook_start", |c, who, today| {
                let rules = store::house_rules(c, who, today)?;
                let mut start = store::start(c, who, cwd, today)?;
                // 훅이 부른 것이니 훅을 깔라는 절은 싣지 않는다
                start["hooked"] = json!(true);
                reads::record(
                    c,
                    who,
                    &Read {
                        tool: "hook_start",
                        args: reads::picked(
                            &json!({ "cwd": cwd, "source": input["source"] }),
                            &["cwd", "source"],
                        ),
                        words: 0,
                        ids: start_ids(&rules, &start),
                        total: None,
                        full: None,
                    },
                );
                let text = store::start_text(&rules, &start, cwd, today);
                Ok(hook_output(event, format!("{head}\n\n{text}")))
            })
        }
        "PostToolUse" | "PostToolUseFailure" => {
            let failed = event == "PostToolUseFailure";
            if input["tool_name"] != "Bash" || input["is_interrupt"] == true {
                return quiet();
            }
            let command = input["tool_input"]["command"].as_str().unwrap_or("");
            let output = if failed {
                input["error"].as_str().unwrap_or("").to_string()
            } else {
                let r = &input["tool_response"];
                format!(
                    "{}\n{}",
                    r["stdout"].as_str().unwrap_or(""),
                    r["stderr"].as_str().unwrap_or("")
                )
            };
            if !failed && !recall::looks_failed(&output) {
                return quiet();
            }
            let cmd = recall::command_tokens(command);
            let err = recall::error_tokens(&output, failed);
            if err.is_empty() {
                return quiet();
            }
            let seen = recall::seen(&session);
            with(key, "hook_recall", |c, who, today| {
                let docs = store::recall_docs(c, who.user, today)?;
                let picks = recall::pick(&docs, &cmd, &err, &output, &seen);
                let ids: Vec<String> = picks.iter().map(|p| p.doc.id.clone()).collect();
                reads::record(
                    c,
                    who,
                    &Read {
                        tool: "hook_recall",
                        args: json!({ "event": event }),
                        words: (cmd.len() + err.len()) as i64,
                        ids: ids.clone(),
                        total: Some(ids.len() as i64),
                        full: None,
                    },
                );
                if picks.is_empty() {
                    return Ok(json!({}));
                }
                recall::remember(&session, &ids);
                Ok(hook_output(event, recall::context_text(&picks)))
            })
        }
        _ => quiet(),
    }
}

/// 처음 설정: AI 도구에 붙일 글 보기, 마친 것 적기, 하지 않기, 이 기기에 떠올리기 훅 깔기
pub fn setup(key: &Key, args: &Value) -> Out {
    if args["action"] == "hook" {
        return Ok(hook_steps(
            key,
            args[upload::ORIGIN_ARG].as_str().unwrap_or(""),
        ));
    }
    with(key, "pensieve_setup", |c, who, _| {
        store::setup(c, who, args)
    })
}

/// 훅 플러그인이 있는 마켓과 플러그인
const HOOK_MARKET: &str = "kimhyunsoon/donote";
const HOOK_PLUGIN: &str = "pensieve-hooks@donote";

/// 기기의 AI 가 차례로 실행할 훅 설치 명령. 키 글은 일회용 코드로 받아 바로 설정에 넘겨 대화에 남지 않는다
fn hook_steps(key: &Key, origin: &str) -> Value {
    let code = keys::new_code(key.user_id, key.id);
    let claim = format!(
        "curl -fsS -X POST '{origin}/api/mcp/hook/claim' -H 'content-type: application/json' \
         -d \"{{\\\"code\\\":\\\"{code}\\\",\\\"device\\\":\\\"$(hostname | tr -cd 'A-Za-z0-9._-')\\\"}}\" \
         | claude plugin configure {HOOK_PLUGIN} --values-stdin"
    );
    json!({
        "steps": [
            {
                "why": "훅이 쓰는 도구 확인. 없으면 사용자 승인 뒤 깐다(sudo 가 필요하면 명령을 보이고 사용자가 실행)",
                "run": "command -v sh && command -v curl"
            },
            {
                "why": "플러그인 설치",
                "run": format!("claude plugin install pensieve-hooks --marketplace {HOOK_MARKET} --json")
            },
            {
                "why": "이 기기의 떠올리기 토큰을 받아 플러그인 설정에 넣기. 출력에 토큰은 나오지 않는다",
                "run": claim
            }
        ],
        "note": "steps 의 run 을 차례로 그대로 실행한다. 일회용 코드는 10분 동안 한 번만 쓰이고, 실패하면 hook 을 다시 불러 새 명령을 받는다. 마치면 Claude Code 를 다시 시작해야 훅이 켜진다고 사용자에게 알린다. 키 화면에는 이 연결의 키 하나에 기기 수로만 보이고, 그 키를 지우면 함께 지워진다. 훅은 세션을 시작하면 작업 폴더(git 최상위)와 원격 저장소 이름(owner/name)을 donote 에 알리고 시작 묶음을 싣는다."
    })
}

/// 결과에 나온 기억 id. 같은 것은 한 번
fn found_ids(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(id)) = m.get("id")
                && id.starts_with("m_")
                && !out.contains(id)
            {
                out.push(id.clone());
            }
            m.values().for_each(|x| found_ids(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| found_ids(x, out)),
        _ => {}
    }
}

/// 읽기 도구를 부르고 성공하면 읽기 기록에 남긴다
fn reading(
    key: &Key,
    tool: &'static str,
    args: &Value,
    fields: &[&str],
    f: impl FnOnce(&Connection, Who, NaiveDate) -> store::Result<Value>,
) -> Out {
    with(key, tool, |c, who, today| {
        let v = f(c, who, today)?;
        let mut ids = vec![];
        match tool {
            "pensieve_get" => ids.extend(v["id"].as_str().map(String::from)),
            "pensieve_search" | "pensieve_due" => found_ids(&v["results"], &mut ids),
            _ => found_ids(&v, &mut ids),
        }
        let words = if tool == "pensieve_search" {
            args.get("query")
                .and_then(Value::as_str)
                .map_or(0, |q| q.split_whitespace().count() as i64)
        } else {
            0
        };
        reads::record(
            c,
            who,
            &Read {
                tool,
                args: reads::picked(args, fields),
                words,
                ids,
                total: v["total"].as_i64(),
                full: v["all_words"].as_i64(),
            },
        );
        Ok(v)
    })
}

pub fn search(key: &Key, args: &Value) -> Out {
    let fields = ["query", "kind", "area", "key", "project", "status"];
    // 질의 벡터는 DB 연결을 잡기 전에 만든다
    let qvec = args
        .get("query")
        .and_then(Value::as_str)
        .and_then(crate::pensieve::embed::query);
    reading(key, "pensieve_search", args, &fields, |c, who, today| {
        store::search_with(c, who, args, today, qvec.as_deref())
    })
}

pub fn get(key: &Key, args: &Value) -> Out {
    reading(key, "pensieve_get", args, &["id"], |c, who, today| {
        store::get(c, who, args, today)
    })
}

pub fn projects(key: &Key, args: &Value) -> Out {
    reading(key, "pensieve_projects", args, &[], store::projects)
}

pub fn due(key: &Key, args: &Value) -> Out {
    reading(
        key,
        "pensieve_due",
        args,
        &["within_days"],
        |c, who, today| store::due(c, who, args, today),
    )
}

/// 쓰임 신호. 자기 호출은 읽기 기록에 남기지 않는다
pub fn usage(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_usage", |c, who, today| {
        reads::usage(c, who, args, today)
    })
}

/// 목록이나 객체 칸을 JSON 글로 감싸 보내는 클라이언트가 있어, 그 글이 같은 꼴의 JSON 이면 풀어서 받는다.
/// 푼 값은 다른 값과 같은 검사를 탄다
fn unquoted(args: &Value, fields: &[&str]) -> Value {
    let mut out = args.clone();
    for f in fields {
        let Some(Value::String(raw)) = args.get(*f) else {
            continue;
        };
        let t = raw.trim();
        if !(t.starts_with('[') || t.starts_with('{')) {
            continue;
        }
        if let Ok(v @ (Value::Array(_) | Value::Object(_))) = serde_json::from_str::<Value>(t) {
            out[*f] = v;
        }
    }
    out
}

const WRITE_LISTS: &[&str] = &[
    "keys",
    "areas",
    "sources",
    "body",
    "links",
    "props",
    "add_keys",
    "add_sources",
];

pub fn write(key: &Key, args: &Value) -> Out {
    let args = unquoted(args, WRITE_LISTS);
    // 새 기억의 벡터는 DB 연결을 잡기 전에 만든다
    let pvec = if args.get("id").is_none_or(Value::is_null) {
        crate::pensieve::embed::passage_of(&args)
    } else {
        None
    };
    with(key, "pensieve_write", |c, who, today| {
        store::write_with(c, who, &args, today, pvec.as_deref())
    })
}

pub fn link(key: &Key, args: &Value) -> Out {
    let args = unquoted(args, &["add", "close"]);
    with(key, "pensieve_link", |c, who, today| {
        store::link(c, who, &args, today)
    })
}

pub fn retire(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_retire", |c, who, today| {
        store::retire(c, who, args, today)
    })
}

pub fn extend(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_extend", |c, who, today| {
        store::extend(c, who, args, today)
    })
}

pub fn forget(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_forget", |c, who, _| {
        store::forget(c, who, args)
    })
}

pub fn cursor(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_cursor", |c, who, _| {
        store::cursors(c, who, args)
    })
}

pub fn cursor_set(key: &Key, args: &Value) -> Out {
    with(key, "pensieve_cursor_set", |c, who, _| {
        store::set_cursor(c, who, args)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Claude Code 는 훅 글이 10,000자를 넘으면 앞 2000자만 보이므로, 머리글을 붙인 묶음은 그 안에 든다
    #[test]
    fn heads_fit_hook_limit() {
        for head in [COMPACT_HEAD, OPEN_HEAD] {
            assert!(head.chars().count() + 2 + store::START_HOOK_MAX <= 10_000);
        }
    }

    #[test]
    fn start_head_by_source_and_entry() {
        let head = |source: &str, entry: Option<&str>, attended: &str| {
            start_head(&json!({ "source": source, "entry": entry, "attended": attended }))
        };
        for source in ["startup", "clear"] {
            assert_eq!(head(source, Some("cli"), "1"), Some(OPEN_HEAD));
            assert_eq!(head(source, Some("claude-vscode"), ""), Some(OPEN_HEAD));
            assert_eq!(head(source, Some("sdk-cli"), "0"), None);
            assert_eq!(head(source, Some("sdk-py"), ""), None);
            assert_eq!(head(source, Some("cli"), "0"), None);
            assert_eq!(head(source, Some(""), "1"), None);
            assert_eq!(head(source, None, "1"), None);
        }
        for source in ["resume", "fork"] {
            assert_eq!(head(source, Some("cli"), "1"), None);
        }
        assert_eq!(head("compact", None, ""), Some(COMPACT_HEAD));
        assert_eq!(head("compact", Some("sdk-cli"), "0"), Some(COMPACT_HEAD));
    }
}

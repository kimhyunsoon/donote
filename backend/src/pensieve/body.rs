//! 기억의 본문. 페이지 블럭 형식의 부분집합이고 검사는 페이지 블럭 검사를 그대로 쓴다.
//! 알림이 나가거나 파일과 표의 주인이 생기는 블럭과 조각은 받지 않는다
use serde_json::{Value, json};

use crate::docs::Object;
use crate::docs::check::random_id;
use crate::docs::content::{self, Ref, Target};
use crate::docs::page;

pub const TYPES: [&str; 8] = [
    "text", "heading", "check", "bullet", "number", "toggle", "code", "pageref",
];
/// 조각 가운데 Pensieve 에 쓰지 않는 것
const NO_PIECES: [&str; 4] = ["user", "file", "remind", "icon"];
pub const MAX_BYTES: usize = 64 * 1024;

pub struct Body {
    /// 저장하는 모양. 블럭 id 는 쓸 때마다 새로 준다
    pub blocks: Vec<Object>,
    /// 가리키는 다른 기억
    pub memories: Vec<String>,
}

/// 받은 블럭 목록을 검사한다. 오류 문장은 블럭 순서(1부터)를 적는다
pub fn parse(v: &Value) -> Result<Body, Vec<String>> {
    let Value::Array(list) = v else {
        return Err(vec![
            "body 는 블럭 객체의 목록이어야 해요. 예: [{\"t\":\"text\",\"c\":[\"글\"]}]".into(),
        ]);
    };
    let mut errors = vec![];
    let mut blocks = vec![];
    let mut refs: Vec<Ref> = vec![];
    for (i, b) in list.iter().enumerate() {
        let at = format!("body {}번째 블럭", i + 1);
        let Value::Object(m) = b else {
            errors.push(format!("{at}: 블럭은 객체여야 해요"));
            continue;
        };
        let mut m = m.clone();
        m.remove("id");
        m.remove("rev");
        let t = page::kind_of(&m);
        if !TYPES.contains(&t) {
            errors.push(format!(
                "{at}: t 는 {} 중 하나여야 해요. Pensieve 에는 remind, file, table, page 블럭을 쓰지 않아요",
                TYPES.join(", ")
            ));
            continue;
        }
        let banned = content::list(&m, "c").iter().find_map(|p| {
            let o = p.as_object()?;
            NO_PIECES.iter().find(|k| o.contains_key(**k))
        });
        if let Some(k) = banned {
            errors.push(format!(
                "{at}: Pensieve 에는 {k} 조각을 쓰지 않아요. 글자로 바꿔 주세요"
            ));
            continue;
        }
        let id = Some(random_id('b'));
        if let Some(out) = page::block(&m, &at, id, &mut refs, &mut errors) {
            blocks.push(out);
        }
    }
    let mut memories = vec![];
    for r in refs {
        match r.target {
            Target::Memory(id) => {
                if !memories.contains(&id) {
                    memories.push(id);
                }
            }
            Target::Page(_) => {}
            _ => errors.push(format!(
                "{}: Pensieve 에는 페이지 참조와 기억 참조만 쓸 수 있어요",
                r.at
            )),
        }
    }
    if errors.is_empty() {
        let size = serde_json::to_string(&blocks).map_or(0, |s| s.len());
        if size > MAX_BYTES {
            errors.push(format!(
                "body 가 너무 길어요({}KB). {}KB 까지 써 주세요. 길면 기억을 나눠 서로 가리키게 해 주세요",
                size / 1024,
                MAX_BYTES / 1024
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Body { blocks, memories })
}

/// 저장한 글을 블럭 목록으로. 읽지 못하면 빈 목록
pub fn load(text: Option<&str>) -> Vec<Object> {
    text.and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default()
}

/// AI 에게 보이는 모양. 블럭 id 는 다시 쓸 때 쓰이지 않으므로 뺀다
pub fn shown(blocks: &[Object]) -> Value {
    Value::Array(
        blocks
            .iter()
            .map(|b| {
                let mut b = b.clone();
                b.remove("id");
                Value::Object(b)
            })
            .collect(),
    )
}

/// 찾기와 조각에 쓰는 글자. 블럭 하나가 한 줄
pub fn plain(blocks: &[Object]) -> String {
    let none = |_: &str| None;
    blocks
        .iter()
        .map(|b| content::plain(content::list(b, "c"), &none, &none))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 본문에 든 기억 참조
pub fn memories(blocks: &[Object]) -> Vec<String> {
    let mut out = vec![];
    for b in blocks {
        for p in content::list(b, "c") {
            if let Some(id) = p.get("memory").and_then(Value::as_str)
                && !out.iter().any(|x| x == id)
            {
                out.push(id.to_string());
            }
        }
    }
    out
}

/// 본문이 이 페이지를 가리키는지. pageref 블럭과 글 속 페이지 조각을 본다
pub fn points_to(blocks: &[Object], page: &str) -> bool {
    blocks.iter().any(|b| {
        b.get("page").and_then(Value::as_str) == Some(page)
            || content::list(b, "c")
                .iter()
                .any(|p| p.get("page").and_then(Value::as_str) == Some(page))
    })
}

/// 글 하나를 본문으로. 시험과 기본값에 쓴다
pub fn of_text(s: &str) -> Value {
    json!([{ "t": "text", "c": [s] }])
}

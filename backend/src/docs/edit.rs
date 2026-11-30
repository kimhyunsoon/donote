//! 값만 바꾸는 수동 수정. 여기서 만든 글도 검사기를 지나야 저장된다
use std::ops::Range;

use pulldown_cmark::{Event, Tag, TagEnd};
use serde_json::{Map, Value};

use super::cal::STATUSES;
use super::markdown::{self, line_of};
use super::paths::Kind;
use super::target::Target;
use super::values::is_empty;
use super::{items_key, table};

/// 할 일 줄의 체크를 바꾼다. 그 줄이 할 일 줄이 아니면 None
pub fn checkbox(text: &str, line: usize, checked: bool) -> Option<String> {
    let mut items: Vec<usize> = vec![];
    for (event, range) in markdown::parser(text).into_offset_iter() {
        match event {
            Event::Start(Tag::Item) => items.push(line_of(text, range.start)),
            Event::End(TagEnd::Item) => {
                items.pop();
            }
            Event::TaskListMarker(_) if items.last() == Some(&line) => {
                let open = range.start + text[range.clone()].find('[')? + 1;
                let close = range.start + text[range].find(']')?;
                let mark = if checked { "x" } else { " " };
                return Some(format!("{}{mark}{}", &text[..open], &text[close..]));
            }
            _ => {}
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// 화면에서 바꿀 수 없는 칸
    Field,
    Item,
    Value,
}

/// 표의 칸이나 일정의 값 하나를 바꾼 글. 빈 값은 키를 뺀다
pub fn cell(
    kind: Kind,
    data: &Value,
    id: &str,
    key: &str,
    value: &Value,
) -> Result<String, Refused> {
    let empty = is_empty(value);
    match kind {
        Kind::Markdown => return Err(Refused::Field),
        Kind::Table => {
            let column = data["columns"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["key"] == key)
                .ok_or(Refused::Field)?;
            let kind = column["type"].as_str().unwrap_or("");
            if !["check", "select", "multi", "file"].contains(&kind) {
                return Err(Refused::Field);
            }
            let options: Vec<String> = column["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| o.as_str().map(String::from))
                .collect();
            if !empty && table::cell(kind, &options, value).is_err() {
                return Err(Refused::Value);
            }
        }
        Kind::Cal => {
            let ok = match key {
                "done" => value.is_boolean(),
                "status" => value.as_str().is_some_and(|s| STATUSES.contains(&s)),
                _ => return Err(Refused::Field),
            };
            if !empty && !ok {
                return Err(Refused::Value);
            }
        }
    }
    let mut data = data.clone();
    let item: &mut Map<String, Value> = items_key(kind)
        .and_then(|(list, _)| data.get_mut(list)?.as_array_mut())
        .and_then(|a| a.iter_mut().find(|i| i["id"] == id))
        .and_then(Value::as_object_mut)
        .ok_or(Refused::Item)?;
    if empty {
        item.shift_remove(key);
    } else {
        item.insert(key.into(), value.clone());
    }
    Ok(data.to_string())
}

/// 파일 하나를 가리키는 마크다운
pub fn file_link(id: &str, name: &str, image: bool) -> String {
    let mut label = String::new();
    for c in name.chars() {
        if "\\`*_[]<>&~|!".contains(c) {
            label.push('\\');
        }
        label.push(c);
    }
    format!("{}[{label}](file:{id})", if image { "!" } else { "" })
}

/// 바깥쪽 블록의 줄 범위
fn blocks(text: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut depth = 0;
    for (event, range) in markdown::parser(text).into_offset_iter() {
        let top = depth == 0;
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => {
                depth -= 1;
                continue;
            }
            _ => {}
        }
        if top {
            let end = range.start + text[range.clone()].trim_end().len();
            out.push(line_of(text, range.start)..line_of(text, end));
        }
    }
    out
}

fn file_ids(text: &str) -> Vec<String> {
    markdown::links(text)
        .into_iter()
        .filter_map(|l| match l.target {
            Target::File(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// `line` 번째 줄 뒤에 한 문단씩 넣는다. None 이면 문서 끝이다.
/// 블록 가운데이거나 글자로만 보일 자리면 None
pub fn attach(text: &str, line: Option<usize>, links: &[String]) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let after = line.unwrap_or(lines.len());
    // 첫 줄은 제목이라 그 앞에는 넣지 못한다
    if after == 0 || after > lines.len() || links.is_empty() {
        return None;
    }
    if blocks(text)
        .iter()
        .any(|b| b.start <= after && after < b.end)
    {
        return None;
    }
    let head = lines[..after].concat();
    let blank = lines[after..]
        .iter()
        .take_while(|l| l.trim().is_empty())
        .count();
    let rest = lines[after + blank..].concat();
    let mut out = format!("{}\n\n{}\n", head.trim_end(), links.join("\n\n"));
    if !rest.is_empty() {
        out.push('\n');
        out.push_str(&rest);
    }
    let before = markdown::links(text).len();
    let added = file_ids(&out).len() == file_ids(text).len() + links.len();
    (added && markdown::links(&out).len() == before + links.len()).then_some(out)
}

/// 문서가 이 파일을 가리키는지. 형식이 어긋나 읽지 못한 문서는 글자로 찾는다
pub fn mentions(text: &str, files: &[String], id: &str) -> bool {
    files.iter().any(|f| f == id) || text.contains(&format!("file:{id}"))
}

/// 응답에 넣는 오류 이름
impl From<Refused> for &'static str {
    fn from(r: Refused) -> Self {
        match r {
            Refused::Field => "not_editable",
            Refused::Item => "no_item",
            Refused::Value => "invalid_value",
        }
    }
}

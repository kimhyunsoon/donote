//! 화면에서 온 표의 연산. 보던 값(`was`)이 지금과 다르면 적용하지 않는다.
//! 이미 그 값이면 같은 연산이 다시 와도 된다
use std::collections::HashSet;

use serde_json::{Map, Value, json};

use super::edit::Refused;
use super::table::{self, Table, type_of};
use super::values::is_id;
use super::{Object, content, id_of};

type Result<T> = std::result::Result<T, Refused>;

fn bad(why: impl Into<String>) -> Refused {
    Refused::Bad(why.into())
}

/// 화면이 보던 표가 아니다
fn changed(table: &str, now: Value) -> Refused {
    Refused::Changed(json!({ "table": table, "now": now }))
}

pub fn is_op(op: &str) -> bool {
    matches!(
        op,
        "cell"
            | "row_insert"
            | "row_remove"
            | "row_move"
            | "col_insert"
            | "col_set"
            | "col_remove"
            | "col_move"
    )
}

struct Op<'a> {
    table: &'a str,
    m: &'a Object,
}

impl Op<'_> {
    fn get(&self, key: &str) -> Result<&Value> {
        self.m.get(key).ok_or_else(|| bad(key))
    }

    fn text(&self, key: &str) -> Result<&str> {
        self.get(key)?.as_str().ok_or_else(|| bad(key))
    }

    fn object(&self, key: &str) -> Result<&Object> {
        self.get(key)?.as_object().ok_or_else(|| bad(key))
    }

    fn changed(&self, now: impl Into<Value>) -> Refused {
        changed(self.table, now.into())
    }

    /// 놓을 자리. 앞의 것이 사라졌으면 화면이 낡은 것이다
    fn place(&self, list: &[Object]) -> Result<usize> {
        match self.get("after")? {
            Value::Null => Ok(0),
            Value::String(id) => match position(list, id) {
                Some(i) => Ok(i + 1),
                None => Err(self.changed(Value::Null)),
            },
            _ => Err(bad("after")),
        }
    }

    /// 자리 바꾸기
    fn shift(&self, list: &mut Vec<Object>) -> Result<()> {
        let id = self.text("id")?;
        if self.get("after")?.as_str() == Some(id) {
            return Err(bad("after"));
        }
        let Some(from) = position(list, id) else {
            return Err(self.changed(Value::Null));
        };
        self.place(list)?;
        let item = list.remove(from);
        let at = self.place(list)?;
        list.insert(at, item);
        Ok(())
    }

    /// 이 열에 넣을 값. 화면이 보던 종류나 구분이 아니면 화면이 낡은 것이다
    fn value(&self, t: &Table, col: &str, kind: &str, v: &Value) -> Result<Option<Value>> {
        let Some(c) = t.col(col).filter(|c| type_of(c) == kind) else {
            return Err(self.changed(Value::Null));
        };
        if kind == "kind"
            && v.is_string()
            && !content::list(c, "kinds").iter().any(|k| k["id"] == *v)
        {
            return Err(self.changed(json!(c)));
        }
        table::value(c, v).map_err(Refused::Bad)
    }
}

fn position(list: &[Object], id: &str) -> Option<usize> {
    list.iter().position(|i| id_of(i) == Some(id))
}

/// 화면이 보던 칸을 저장하는 모양으로. 빈 칸이면 None
fn seen(kind: &str, v: &Value) -> Option<Value> {
    match v {
        Value::Null | Value::Bool(false) => None,
        Value::Array(_) if kind == "content" => {
            let list = content::pieces(Some(v), true, "", &mut vec![], &mut vec![]);
            (!list.is_empty()).then_some(Value::Array(list))
        }
        v => Some(v.clone()),
    }
}

/// 칸을 열 순서로 다시 적는다
fn put(t: &mut Table, row: usize, col: &str, v: Option<Value>) {
    let keys: Vec<String> = t.cols.iter().filter_map(id_of).map(String::from).collect();
    let Some(r) = t.rows.get_mut(row) else { return };
    match v {
        Some(v) => r.insert(col.into(), v),
        None => r.shift_remove(col),
    };
    *r = in_order(&keys, r);
}

fn in_order(keys: &[String], row: &Object) -> Object {
    std::iter::once("id")
        .chain(keys.iter().map(String::as_str))
        .filter_map(|k| Some((k.to_string(), row.get(k)?.clone())))
        .collect()
}

fn reorder(t: &mut Table) {
    let keys: Vec<String> = t.cols.iter().filter_map(id_of).map(String::from).collect();
    for r in &mut t.rows {
        *r = in_order(&keys, r);
    }
}

pub fn apply(t: &mut Table, id: &str, op: &str, m: &Object) -> Result<()> {
    let o = Op { table: id, m };
    match op {
        "cell" => cell(&o, t),
        "row_insert" => insert_row(&o, t),
        "row_remove" => remove_row(&o, t),
        "row_move" => o.shift(&mut t.rows),
        "col_insert" => insert_col(&o, t),
        "col_set" => set_col(&o, t),
        "col_remove" => remove_col(&o, t),
        "col_move" => {
            o.shift(&mut t.cols)?;
            reorder(t);
            Ok(())
        }
        _ => Err(bad("op")),
    }
}

fn cell(o: &Op, t: &mut Table) -> Result<()> {
    let (row, col, kind) = (o.text("row")?, o.text("col")?, o.text("t")?);
    let v = o.value(t, col, kind, o.get("value")?)?;
    let was = seen(kind, o.get("was")?);
    let Some(i) = t.position(row) else {
        return Err(o.changed(Value::Null));
    };
    let now = t.rows[i].get(col).cloned();
    if now == v {
        return Ok(());
    }
    if now != was {
        return Err(o.changed(now));
    }
    put(t, i, col, v);
    Ok(())
}

fn insert_row(o: &Op, t: &mut Table) -> Result<()> {
    let (from, types) = (o.object("row")?, o.object("types")?);
    let id = id_of(from)
        .filter(|s| is_id(s, 'r'))
        .ok_or_else(|| bad("id"))?;
    let mut row = Map::new();
    row.insert("id".into(), json!(id));
    for (col, v) in from.iter().filter(|(k, _)| *k != "id") {
        let kind = types.get(col).and_then(Value::as_str);
        let kind = kind.ok_or_else(|| bad("types"))?;
        if let Some(v) = o.value(t, col, kind, v)? {
            row.insert(col.clone(), v);
        }
    }
    if let Some(i) = t.position(id) {
        return if t.rows[i] == row {
            Ok(())
        } else {
            Err(o.changed(json!(t.rows[i])))
        };
    }
    // 자리를 적지 않으면 끝이다
    let at = if o.m.contains_key("after") {
        o.place(&t.rows)?
    } else {
        t.rows.len()
    };
    t.rows.insert(at, row);
    reorder(t);
    Ok(())
}

/// 이미 없는 행은 지워진 것으로 본다
fn remove_row(o: &Op, t: &mut Table) -> Result<()> {
    let id = o.text("id")?;
    let was = o.object("was")?;
    let Some(i) = t.position(id) else {
        return Ok(());
    };
    let now = &t.rows[i];
    let mut cells = t.cols.iter().filter_map(|c| Some((id_of(c)?, type_of(c))));
    let same = cells.all(|(c, kind)| now.get(c).cloned() == was.get(c).and_then(|v| seen(kind, v)));
    if !same {
        return Err(o.changed(json!(now)));
    }
    t.rows.remove(i);
    Ok(())
}

fn insert_col(o: &Op, t: &mut Table) -> Result<()> {
    let col = table::one(o.get("col")?).map_err(Refused::Bad)?;
    let cells = o.object("cells")?;
    let id = id_of(&col).unwrap_or("").to_string();
    if let Some(now) = t.col(&id) {
        return if *now == col {
            Ok(())
        } else {
            Err(o.changed(json!(now)))
        };
    }
    // 자동 이름은 표에서 하나뿐이다
    if let Some(now) = t.cols.iter().find(|c| c["name"] == col["name"]) {
        return Err(o.changed(json!(now)));
    }
    let at = o.place(&t.cols)?;
    let mut found = vec![];
    for (row, v) in cells {
        let Some(i) = t.position(row) else {
            return Err(o.changed(Value::Null));
        };
        found.push((i, table::value(&col, v).map_err(Refused::Bad)?));
    }
    t.cols.insert(at, col);
    for (i, v) in found {
        put(t, i, &id, v);
    }
    Ok(())
}

/// 별칭과 구분 목록. 목록에서 빠진 구분을 쓰던 칸은 비운다
fn set_col(o: &Op, t: &mut Table) -> Result<()> {
    let col = table::one(o.get("col")?).map_err(Refused::Bad)?;
    let was = o.object("was")?;
    let id = id_of(&col).unwrap_or("").to_string();
    let Some(i) = position(&t.cols, &id) else {
        return Err(o.changed(Value::Null));
    };
    let now = &t.cols[i];
    if *now == col {
        return Ok(());
    }
    if now != was {
        return Err(o.changed(json!(now)));
    }
    if type_of(now) != type_of(&col) || now["name"] != col["name"] {
        return Err(bad("열의 종류와 자동 이름은 바꿀 수 없어요"));
    }
    let kept: HashSet<&str> = content::list(&col, "kinds")
        .iter()
        .filter_map(|k| k["id"].as_str())
        .collect();
    if type_of(&col) == "kind" {
        for r in &mut t.rows {
            let gone = r
                .get(&id)
                .and_then(Value::as_str)
                .is_some_and(|k| !kept.contains(k));
            if gone {
                r.shift_remove(&id);
            }
        }
    }
    t.cols[i] = col;
    Ok(())
}

/// 이미 없는 열은 지워진 것으로 본다. 열 하나는 남아 있어야 한다
fn remove_col(o: &Op, t: &mut Table) -> Result<()> {
    let id = o.text("id")?;
    let (was, cells) = (o.object("was")?, o.object("cells")?);
    let Some(i) = position(&t.cols, id) else {
        return Ok(());
    };
    let now = &t.cols[i];
    if now != was || t.cols.len() == 1 {
        return Err(o.changed(json!(now)));
    }
    let kind = type_of(now);
    let other = t.rows.iter().any(|r| {
        let was = id_of(r).and_then(|r| cells.get(r));
        r.get(id)
            .is_some_and(|v| was.and_then(|w| seen(kind, w)).as_ref() != Some(v))
    });
    if other {
        return Err(o.changed(json!(now)));
    }
    t.cols.remove(i);
    for r in &mut t.rows {
        r.shift_remove(id);
    }
    Ok(())
}

//! 화면에서 온 연산을 문서에 적용한다. 결과는 검사기를 지나야 저장된다
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use super::check::random_id;
use super::content::Target;
use super::library::{Snapshot, head_rev, rev_of, with_rev};
use super::page::{self, Page, owned};
use super::paths::{self, Kind};
use super::table::{self, Table};
use super::{Object, id_of, table_edit};

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// 없는 페이지
    Missing,
    /// 화면이 보던 내용이 아니다. 지금 내용을 함께 준다
    Changed(Value),
    /// 다른 페이지가 참조하고 있다
    Referenced(Vec<Value>),
    /// 없는 파일을 가리킨다
    NoFile(Vec<String>),
    Bad(String),
}

type Result<T> = std::result::Result<T, Refused>;

fn bad(why: impl Into<String>) -> Refused {
    Refused::Bad(why.into())
}

/// 한 묶음의 연산을 적용하는 중간 모양
pub struct Draft<'a> {
    base: &'a Snapshot,
    /// 바뀐 페이지. None 은 지운 것이다
    pages: BTreeMap<String, Option<Page>>,
    /// 바뀐 표
    tables: BTreeMap<String, Table>,
    tables_gone: BTreeSet<String>,
    /// 일시 열을 지운 표
    undated: BTreeSet<String>,
    /// 다른 페이지로 옮긴 것이 있다
    pub crossed: bool,
}

impl<'a> Draft<'a> {
    pub fn new(base: &'a Snapshot) -> Draft<'a> {
        Draft {
            base,
            pages: BTreeMap::new(),
            tables: BTreeMap::new(),
            tables_gone: BTreeSet::new(),
            undated: BTreeSet::new(),
            crossed: false,
        }
    }

    pub fn page(&self, id: &str) -> Option<&Page> {
        match self.pages.get(id) {
            Some(p) => p.as_ref(),
            None => self.base.page(id),
        }
    }

    fn page_mut(&mut self, id: &str) -> Result<&mut Page> {
        let now = self.page(id).ok_or(Refused::Missing)?.clone();
        let slot = self.pages.entry(id.to_string()).or_insert(Some(now));
        slot.as_mut().ok_or(Refused::Missing)
    }

    pub fn table(&self, id: &str) -> Option<&Table> {
        if self.tables_gone.contains(id) {
            return None;
        }
        self.tables.get(id).or_else(|| self.base.table(id))
    }

    /// 지워지지 않은 모든 페이지 id
    fn ids(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self
            .base
            .docs
            .values()
            .filter(|d| d.kind == Kind::Page)
            .map(|d| d.id.clone())
            .collect();
        out.extend(self.pages.keys().cloned());
        out.retain(|id| self.page(id).is_some());
        out
    }

    /// 이 블럭이 지금 있는 페이지
    fn home(&self, block: &str) -> Option<String> {
        self.ids()
            .into_iter()
            .find(|id| self.page(id).is_some_and(|p| p.position(block).is_some()))
    }

    fn block(&self, page: &str, id: &str) -> Option<&Object> {
        let p = self.page(page)?;
        p.blocks.get(p.position(id)?)
    }

    fn changed(&self, page: &str, ids: &[&str]) -> Refused {
        let now: Map<String, Value> = ids
            .iter()
            .map(|id| {
                (
                    id.to_string(),
                    self.block(page, id).map_or(Value::Null, with_rev),
                )
            })
            .collect();
        Refused::Changed(json!({ "blocks": now }))
    }

    /// 놓을 자리. 앞 블럭이 사라졌으면 화면이 낡은 것이다
    fn place(&self, page: &str, after: &Value) -> Result<usize> {
        let p = self.page(page).ok_or(Refused::Missing)?;
        match after {
            Value::Null => Ok(0),
            Value::String(id) => match p.position(id) {
                Some(i) => Ok(i + 1),
                None => Err(self.changed(page, &[id])),
            },
            _ => Err(bad("after")),
        }
    }

    pub fn apply(&mut self, page: &str, op: &Value) -> Result<()> {
        if self.page(page).is_none() {
            return Err(Refused::Missing);
        }
        let Value::Object(m) = op else {
            return Err(bad("op"));
        };
        let text = |k: &str| m.get(k).and_then(Value::as_str);
        if let Some(op) = text("op").filter(|op| table_edit::is_op(op)) {
            let table = text("table").ok_or_else(|| bad("table"))?;
            return self.edit_table(table, op, m);
        }
        let id = || text("id").ok_or_else(|| bad("id"));
        let rev = || text("rev").ok_or_else(|| bad("rev"));
        let after = || m.get("after").ok_or_else(|| bad("after"));
        match text("op") {
            Some("insert") => self.insert(page, after()?, m),
            Some("set") => {
                let block =
                    page::one(m.get("block").unwrap_or(&Value::Null)).map_err(Refused::Bad)?;
                self.set(page, rev()?, block)
            }
            Some("remove") => self.remove(page, id()?, rev()?),
            Some("move") => self.shift(page, id()?, after()?),
            Some("send") => {
                let to = text("to").ok_or_else(|| bad("to"))?;
                self.send(page, id()?, to, m.get("after"))
            }
            Some("head") => self.head(page, rev()?, m),
            Some("table_create") => self.create_table(page, m.get("after"), m),
            _ => Err(bad("op")),
        }
    }

    /// 표가 다른 페이지로 옮겨졌어도 고친다
    fn edit_table(&mut self, id: &str, op: &str, m: &Object) -> Result<()> {
        let Some(now) = self.table(id) else {
            return Err(Refused::Changed(json!({ "table": id, "now": null })));
        };
        let dated = now.has_datetime();
        let mut next = now.clone();
        table_edit::apply(&mut next, id, op, m)?;
        if dated && !next.has_datetime() {
            self.undated.insert(id.to_string());
        }
        let children = next.children();
        self.tables.insert(id.to_string(), next);
        let holder = self.holder(id).ok_or(Refused::Missing)?;
        self.births(&holder, &children, m)
    }

    /// 표 블럭이 놓인 페이지
    fn holder(&self, table: &str) -> Option<String> {
        self.ids().into_iter().find(|p| {
            self.page(p)
                .is_some_and(|p| p.blocks.iter().any(|b| owned(b) == Some(("table", table))))
        })
    }

    /// 칸에 새로 넣은 페이지를 만든다 `{"pages": {"p_..": {title, icon}}}`.
    /// 칸에 없는 것과 이미 있는 페이지는 건너뛴다. 되돌리기로 다시 넣은 칸도 빈 페이지로 되살아난다
    fn births(&mut self, holder: &str, children: &[String], m: &Object) -> Result<()> {
        let Some(list) = m.get("pages") else {
            return Ok(());
        };
        let Value::Object(list) = list else {
            return Err(bad(
                "pages 는 페이지 id 마다 title 과 icon 을 적은 객체여야 해요",
            ));
        };
        for (id, v) in list {
            if !children.contains(id) || self.page(id).is_some() {
                continue;
            }
            let Value::Object(v) = v else {
                return Err(bad("pages"));
            };
            if self.pages.get(id).is_some_and(Option::is_none) {
                self.pages.remove(id);
            }
            self.add_page(id, Some(holder), v)?;
        }
        Ok(())
    }

    /// 이 페이지에 놓인 표의 칸이 그 페이지를 가졌는지
    fn in_cell(&self, page: &str, child: &str) -> bool {
        self.page(page).is_some_and(|p| {
            p.blocks.iter().filter_map(owned).any(|(t, id)| {
                t == "table"
                    && self
                        .table(id)
                        .is_some_and(|t| t.children().iter().any(|c| c == child))
            })
        })
    }

    /// 표 칸이 가진 페이지면 칸에서 뺀다
    fn release(&mut self, id: &str) -> Result<()> {
        let Some(up) = self.page(id).and_then(|p| p.parent.clone()) else {
            return Ok(());
        };
        let tables: Vec<String> = self
            .page(&up)
            .map_or(&[][..], |p| &p.blocks)
            .iter()
            .filter_map(owned)
            .filter(|(t, _)| *t == "table")
            .map(|(_, t)| t.to_string())
            .collect();
        for t in tables {
            let Some(now) = self.table(&t) else { continue };
            if !now.children().iter().any(|c| c == id) {
                continue;
            }
            let mut next = now.clone();
            for r in &mut next.rows {
                for v in r.values_mut() {
                    if let Value::Array(list) = v {
                        list.retain(|p| p.get("child").and_then(Value::as_str) != Some(id));
                    }
                }
                r.retain(|_, v| !v.as_array().is_some_and(Vec::is_empty));
            }
            self.tables.insert(t, next);
        }
        Ok(())
    }

    /// 칸에서 빠진 페이지를 지운다. 지운 페이지의 표가 가진 페이지도 이어서 지운다
    fn drop_released(&mut self) -> Result<()> {
        let mut done: BTreeSet<String> = BTreeSet::new();
        loop {
            let touched: BTreeSet<String> = self
                .tables
                .keys()
                .chain(self.tables_gone.iter())
                .filter(|t| !done.contains(*t))
                .cloned()
                .collect();
            if touched.is_empty() {
                return Ok(());
            }
            let kept: BTreeSet<String> = self
                .tables
                .keys()
                .filter(|t| !self.tables_gone.contains(*t))
                .filter_map(|t| self.table(t))
                .flat_map(Table::children)
                .collect();
            for t in &touched {
                let before = self.base.table(t).map(Table::children).unwrap_or_default();
                for gone in before.iter().filter(|c| !kept.contains(*c)) {
                    // 다른 곳으로 옮긴 페이지는 그 자리의 page 블럭이 가진다
                    let held = self.page(gone).and_then(|p| p.parent.clone());
                    if held.is_some_and(|up| self.child_block(&up, gone).is_none()) {
                        self.drop_pages(gone)?;
                    }
                }
            }
            done.extend(touched);
        }
    }

    /// 일시 열이 없어진 표는 표로 보인다. 그사이 일시 열이 없어진 표를 캘린더로 바꿀 수는 없다
    fn settle_views(&mut self) -> Result<()> {
        let calendar = |b: &&Object| b.get("view").is_some_and(|v| v == "calendar");
        for page in self.ids() {
            let touched = self.pages.contains_key(&page);
            let blocks = self.page(&page).map_or(&[][..], |p| &p.blocks);
            let found: Vec<(String, String)> = blocks
                .iter()
                .filter(calendar)
                .filter_map(|b| Some((id_of(b)?.to_string(), owned(b)?.1.to_string())))
                .filter(|(_, t)| touched || self.tables.contains_key(t))
                .filter(|(_, t)| self.table(t).is_some_and(|t| !t.has_datetime()))
                .collect();
            for (block, table) in found {
                if !self.undated.contains(&table) {
                    return Err(self.changed(&page, &[&block]));
                }
                let p = self.page_mut(&page)?;
                if let Some(b) = p.blocks.iter_mut().find(|b| id_of(b) == Some(&block)) {
                    b.insert("view".into(), json!("table"));
                }
            }
        }
        Ok(())
    }

    /// 놓을 자리. 적지 않으면 페이지 끝이다
    fn place_or_end(&self, page: &str, after: Option<&Value>) -> Result<usize> {
        match after {
            Some(after) => self.place(page, after),
            None => Ok(self.page(page).ok_or(Refused::Missing)?.blocks.len()),
        }
    }

    /// 같은 연산이 다시 와도 한 번만 넣는다
    fn insert(&mut self, page: &str, after: &Value, m: &Object) -> Result<()> {
        let block = page::one(m.get("block").unwrap_or(&Value::Null)).map_err(Refused::Bad)?;
        let id = id_of(&block).unwrap_or("").to_string();
        if let Some(home) = self.home(&id) {
            return if home == page && self.block(page, &id) == Some(&block) {
                Ok(())
            } else {
                Err(self.changed(page, &[&id]))
            };
        }
        let at = self.place(page, after)?;
        match owned(&block) {
            Some(("table", _)) => return Err(bad("표는 table_create 연산으로 만들어요")),
            Some((_, child)) => {
                let new = m.get("page").and_then(Value::as_object);
                let new = new.ok_or_else(|| bad("page"))?;
                self.add_page(child, Some(page), new)?;
            }
            None => {}
        }
        self.page_mut(page)?.blocks.insert(at, block);
        Ok(())
    }

    /// 표 블럭과 표 파일을 함께 만든다 `{block, cols, rows?}`. 같은 연산이 다시 와도 한 번만 만든다
    fn create_table(&mut self, page: &str, after: Option<&Value>, m: &Object) -> Result<()> {
        let block = page::one(m.get("block").unwrap_or(&Value::Null)).map_err(Refused::Bad)?;
        let Some(("table", table)) = owned(&block) else {
            return Err(bad("block 은 표 블럭이어야 해요"));
        };
        let (id, table) = (id_of(&block).unwrap_or("").to_string(), table.to_string());
        if let Some(home) = self.home(&id) {
            return if home == page && self.block(page, &id) == Some(&block) {
                Ok(())
            } else {
                Err(self.changed(page, &[&id]))
            };
        }
        if self.table(&table).is_some() || self.base.docs.contains_key(&paths::table(&table)) {
            return Err(Refused::Changed(json!({ "table": table })));
        }
        let rows = match m.get("rows") {
            None => vec![],
            Some(Value::Array(a)) => a.clone(),
            Some(_) => return Err(bad("rows 는 행의 목록이어야 해요")),
        };
        let head = json!({ "v": 1, "cols": m.get("cols").cloned().unwrap_or(Value::Null) });
        let text: String = std::iter::once(&head)
            .chain(&rows)
            .map(|v| format!("{v}\n"))
            .collect();
        let made = table::parse(&text).map_err(|e| bad(e.join(" / ")))?;
        let Some(made) = made.table().cloned() else {
            return Err(bad("cols"));
        };
        if block.get("view").is_some_and(|v| v == "calendar") && !made.has_datetime() {
            return Err(bad("캘린더 보기는 일시 열이 있는 표에만 쓸 수 있어요"));
        }
        let at = self.place_or_end(page, after)?;
        let children = made.children();
        self.tables_gone.remove(&table);
        self.tables.insert(table, made);
        self.page_mut(page)?.blocks.insert(at, block);
        self.births(page, &children, m)
    }

    fn add_page(&mut self, id: &str, parent: Option<&str>, m: &Object) -> Result<()> {
        if !Kind::Page.is_id(id) {
            return Err(bad("id"));
        }
        if self.page(id).is_some()
            || self.pages.contains_key(id)
            || self.base.docs.contains_key(&paths::page(id))
        {
            return Err(Refused::Changed(json!({ "page": id })));
        }
        let new = Page {
            title: page::title(m.get("title")).ok_or_else(|| bad("title"))?,
            icon: page::icon(m.get("icon")).map_err(bad)?,
            parent: parent.map(String::from),
            blocks: vec![],
        };
        self.pages.insert(id.to_string(), Some(new));
        Ok(())
    }

    /// 맨 위의 새 페이지
    pub fn create(&mut self, id: &str, m: &Object) -> Result<()> {
        self.add_page(id, None, m)
    }

    /// 이 페이지의 맨 끝에 하위 페이지를 만든다
    pub fn create_in(&mut self, id: &str, parent: &str, m: &Object) -> Result<()> {
        if self.page(parent).is_none() {
            return Err(Refused::Missing);
        }
        self.add_page(id, Some(parent), m)?;
        let block = json!({ "id": random_id('b'), "t": "page", "page": id });
        let Value::Object(block) = block else {
            unreachable!()
        };
        self.page_mut(parent)?.blocks.push(block);
        Ok(())
    }

    /// 페이지의 자리를 바꾼다. `parent` 가 None 이면 맨 위로 꺼낸다.
    /// `after` 는 같은 부모 아래의 하위 페이지이고, None 이면 하위 페이지 중 맨 앞, 적지 않으면 맨 끝이다.
    /// 맨 위끼리의 순서는 문서가 아니라 DB 에 있다
    pub fn move_page(
        &mut self,
        id: &str,
        parent: Option<&str>,
        after: Option<Option<&str>>,
    ) -> Result<()> {
        self.page(id).ok_or(Refused::Missing)?;
        self.release(id)?;
        let now = self.page(id).ok_or(Refused::Missing)?;
        let from = now
            .parent
            .clone()
            .filter(|up| self.child_block(up, id).is_some());
        if from.is_none() && parent.is_none() {
            self.page_mut(id)?.parent = None;
        }
        let Some(to) = parent else {
            if let Some(up) = from {
                self.page_mut(&up)?
                    .blocks
                    .retain(|b| owned(b) != Some(("page", id)));
                self.page_mut(id)?.parent = None;
            }
            return Ok(());
        };
        if self.page(to).is_none() {
            return Err(Refused::Missing);
        }
        if self.subtree(id).iter().any(|p| p == to) {
            return Err(bad("페이지를 자기 안으로 옮길 수 없어요"));
        }
        if after == Some(Some(id)) {
            return Err(bad("after"));
        }
        let block = match &from {
            Some(up) => {
                let b = self.child_block(up, id).cloned().ok_or(Refused::Missing)?;
                self.page_mut(up)?
                    .blocks
                    .retain(|b| owned(b) != Some(("page", id)));
                b
            }
            None => {
                let Value::Object(b) = json!({ "id": random_id('b'), "t": "page", "page": id })
                else {
                    unreachable!()
                };
                b
            }
        };
        let blocks = &self.page(to).ok_or(Refused::Missing)?.blocks;
        let at = match after {
            None => blocks.len(),
            Some(None) => blocks
                .iter()
                .position(|b| matches!(owned(b), Some(("page", _))))
                .unwrap_or(blocks.len()),
            Some(Some(sibling)) => match blocks
                .iter()
                .position(|b| owned(b) == Some(("page", sibling)))
            {
                Some(i) => i + 1,
                None => return Err(Refused::Changed(json!({ "page": sibling }))),
            },
        };
        self.page_mut(to)?.blocks.insert(at, block);
        self.page_mut(id)?.parent = Some(to.to_string());
        if from.as_deref() != Some(to) {
            self.crossed = true;
        }
        Ok(())
    }

    /// 부모 페이지에서 이 하위 페이지를 가리키는 블럭
    fn child_block(&self, parent: &str, id: &str) -> Option<&Object> {
        self.page(parent)?
            .blocks
            .iter()
            .find(|b| owned(b) == Some(("page", id)))
    }

    fn set(&mut self, page: &str, rev: &str, block: Object) -> Result<()> {
        let id = id_of(&block).unwrap_or("").to_string();
        let Some(now) = self.block(page, &id) else {
            return Err(self.changed(page, &[&id]));
        };
        if *now == block {
            return Ok(());
        }
        if rev_of(now) != rev {
            return Err(self.changed(page, &[&id]));
        }
        // 하위 페이지와 표는 블럭을 지워야 지워진다
        if owned(now) != owned(&block) {
            return Err(bad("하위 페이지와 표는 다른 블럭으로 바꿀 수 없어요"));
        }
        let p = self.page_mut(page)?;
        if let Some(slot) = p.blocks.iter_mut().find(|b| id_of(b) == Some(&id)) {
            *slot = block;
        }
        Ok(())
    }

    /// 이미 없는 블럭은 지워진 것으로 본다
    fn remove(&mut self, page: &str, id: &str, rev: &str) -> Result<()> {
        let Some(now) = self.block(page, id) else {
            return match self.home(id) {
                None => Ok(()),
                Some(_) => Err(self.changed(page, &[id])),
            };
        };
        if rev_of(now) != rev {
            return Err(self.changed(page, &[id]));
        }
        match owned(now).map(|(t, to)| (t.to_string(), to.to_string())) {
            // 같은 페이지의 표 칸이 이 페이지를 가졌으면 블럭만 뺀다
            Some((t, child)) if t == "page" && self.in_cell(page, &child) => {}
            Some((t, child)) if t == "page" => self.drop_pages(&child)?,
            Some((_, table)) => {
                self.tables_gone.insert(table);
            }
            None => {}
        }
        let p = self.page_mut(page)?;
        p.blocks.retain(|b| id_of(b) != Some(id));
        Ok(())
    }

    /// 페이지 하나를 지운다. 하위 페이지와 그 표도 함께 지운다
    pub fn delete(&mut self, id: &str) -> Result<()> {
        let parent = self.page(id).ok_or(Refused::Missing)?.parent.clone();
        self.release(id)?;
        if let Some(up) = parent.filter(|up| self.page(up).is_some()) {
            self.page_mut(&up)?
                .blocks
                .retain(|b| owned(b) != Some(("page", id)));
        }
        self.drop_pages(id)
    }

    /// 이 페이지를 지우면 함께 지워지는 페이지와 표의 수
    pub fn deleting(&self, id: &str) -> usize {
        self.subtree(id)
            .iter()
            .map(|p| {
                let blocks = self.page(p).map_or(&[][..], |p| &p.blocks);
                1 + blocks
                    .iter()
                    .filter(|b| matches!(owned(b), Some(("table", _))))
                    .count()
            })
            .sum()
    }

    fn subtree(&self, id: &str) -> Vec<String> {
        let mut out = vec![id.to_string()];
        let mut i = 0;
        while i < out.len() {
            let mut found: Vec<String> = vec![];
            for b in self.page(&out[i]).map_or(&[][..], |p| &p.blocks) {
                match owned(b) {
                    Some(("page", c)) => found.push(c.to_string()),
                    Some(("table", t)) => {
                        found.extend(self.table(t).map(Table::children).unwrap_or_default());
                    }
                    _ => {}
                }
            }
            for c in found {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
            i += 1;
        }
        out
    }

    fn drop_pages(&mut self, id: &str) -> Result<()> {
        for gone in self.subtree(id) {
            for b in self.page(&gone).map_or(vec![], |p| p.blocks.clone()) {
                if let Some(("table", t)) = owned(&b) {
                    self.tables_gone.insert(t.to_string());
                }
            }
            self.pages.insert(gone, None);
        }
        Ok(())
    }

    fn shift(&mut self, page: &str, id: &str, after: &Value) -> Result<()> {
        if after.as_str() == Some(id) {
            return Err(bad("after"));
        }
        let Some(block) = self.block(page, id).cloned() else {
            return Err(self.changed(page, &[id]));
        };
        self.place(page, after)?;
        self.page_mut(page)?.blocks.retain(|b| id_of(b) != Some(id));
        let at = self.place(page, after)?;
        self.page_mut(page)?.blocks.insert(at, block);
        Ok(())
    }

    /// 다른 페이지로. 자리를 적지 않으면 끝에 놓는다
    fn send(&mut self, page: &str, id: &str, to: &str, after: Option<&Value>) -> Result<()> {
        if to == page {
            return Err(bad("to"));
        }
        let Some(block) = self.block(page, id).cloned() else {
            // 이미 옮겨졌다
            return match self.home(id) {
                Some(home) if home == to => Ok(()),
                _ => Err(self.changed(page, &[id])),
            };
        };
        let at = match after {
            Some(after) => self.place(to, after)?,
            None => self.page(to).ok_or(Refused::Missing)?.blocks.len(),
        };
        if let Some(("page", child)) = owned(&block) {
            if self.subtree(child).iter().any(|p| p == to) {
                return Err(bad("페이지를 자기 안으로 옮길 수 없어요"));
            }
            self.page_mut(child)?.parent = Some(to.to_string());
        }
        if let Some(("table", t)) = owned(&block) {
            for child in self.table(t).map(Table::children).unwrap_or_default() {
                if self.page(&child).is_some() {
                    self.page_mut(&child)?.parent = Some(to.to_string());
                }
            }
        }
        self.page_mut(page)?.blocks.retain(|b| id_of(b) != Some(id));
        self.page_mut(to)?.blocks.insert(at, block);
        self.crossed = true;
        Ok(())
    }

    fn head(&mut self, page: &str, rev: &str, m: &Object) -> Result<()> {
        let now = self.page(page).ok_or(Refused::Missing)?.clone();
        let mut next = now.clone();
        if let Some(t) = m.get("title") {
            next.title = page::title(Some(t)).ok_or_else(|| bad("title"))?;
        }
        if m.contains_key("icon") {
            next.icon = page::icon(m.get("icon")).map_err(bad)?;
        }
        if head_rev(&next) == head_rev(&now) {
            return Ok(());
        }
        if head_rev(&now) != rev {
            return Err(Refused::Changed(json!({
                "head": { "title": now.title, "icon": now.icon, "rev": head_rev(&now) },
            })));
        }
        *self.page_mut(page)? = next;
        Ok(())
    }

    /// 바뀐 문서. 지운 페이지를 다른 곳이 참조하고 있으면 거부한다
    pub fn finish(mut self) -> Result<Vec<(String, Option<String>)>> {
        self.settle_views()?;
        self.drop_released()?;
        let mut out: Vec<(String, Option<String>)> = vec![];
        for (id, t) in &self.tables {
            out.push((paths::table(id), Some(t.to_text())));
        }
        for (id, p) in &self.pages {
            out.push((paths::page(id), p.as_ref().map(Page::to_text)));
        }
        for t in &self.tables_gone {
            out.push((paths::table(t), None));
        }
        let gone: BTreeSet<&str> = self
            .pages
            .iter()
            .filter(|(_, p)| p.is_none())
            .map(|(id, _)| id.as_str())
            .collect();
        if gone.is_empty() {
            return Ok(out);
        }
        let next = self.base.with(out.clone());
        let mut homes: BTreeMap<String, Value> = BTreeMap::new();
        for d in next.docs.values() {
            let Ok(p) = &d.parsed else { continue };
            let refers = p
                .refs
                .iter()
                .any(|r| matches!(&r.target, Target::Page(id) if gone.contains(id.as_str())));
            if !refers {
                continue;
            }
            let Some(home) = next.home(d) else { continue };
            let (id, title) = (&home.id, home.page().map_or("", |p| p.title.as_str()));
            homes.insert(id.clone(), json!({ "id": id, "title": title }));
        }
        if homes.is_empty() {
            Ok(out)
        } else {
            Err(Refused::Referenced(homes.into_values().collect()))
        }
    }
}

/// 응답에 주는 블럭별 해시
pub fn revs(page: &Page) -> Value {
    page.blocks
        .iter()
        .filter_map(|b| Some((id_of(b)?.to_string(), json!(rev_of(b)))))
        .collect::<Map<String, Value>>()
        .into()
}

/// 응답에 주는 표별 해시. `was` 는 이 묶음을 적용하기 전의 것이다
pub fn table_revs(page: &Page, before: &Snapshot, after: &Snapshot) -> Value {
    page.blocks
        .iter()
        .filter_map(owned)
        .filter(|(t, _)| *t == "table")
        .map(|(_, id)| {
            let revs = json!({ "was": before.table_rev(id), "rev": after.table_rev(id) });
            (id.to_string(), revs)
        })
        .collect::<Map<String, Value>>()
        .into()
}

/// 이 묶음이 다른 페이지로 옮기는지
pub fn crosses(ops: &[Value]) -> bool {
    ops.iter().any(|o| o["op"] == "send")
}

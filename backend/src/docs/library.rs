//! 한 시점의 문서를 화면에 줄 모양으로 바꾼다
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::check::{Docs, Known, whole};
use super::content::{self, Target};
use super::page::{Page, kind_of, owned};
use super::paths::{self, Kind};
use super::repo::{Times, Tree};
use super::table::{Table, type_of};
use super::{Object, Parsed, id_of, parse};

const SEARCH_LIMIT: usize = 50;
/// 홈에서 페이지마다 보이는 블럭과 표의 행
const PREVIEW_BLOCKS: usize = 6;
const PREVIEW_ROWS: usize = 3;

pub struct Doc {
    pub kind: Kind,
    pub id: String,
    /// 내용 해시
    pub rev: String,
    pub text: String,
    /// 형식이 어긋난 문서는 화면이 열 수 없다고 알린다
    pub parsed: Result<Parsed, Vec<String>>,
}

impl Doc {
    fn new(kind: Kind, id: &str, text: String) -> Doc {
        Doc {
            kind,
            id: id.to_string(),
            rev: hash(text.as_bytes()),
            parsed: parse(kind, &text),
            text,
        }
    }

    pub fn page(&self) -> Option<&Page> {
        self.parsed.as_ref().ok()?.page()
    }

    pub fn table(&self) -> Option<&Table> {
        self.parsed.as_ref().ok()?.table()
    }

    pub fn targets(&self) -> impl Iterator<Item = &Target> {
        let refs = self.parsed.as_ref().ok().map_or(&[][..], |p| &p.refs);
        refs.iter().map(|r| &r.target)
    }

    pub fn files(&self) -> impl Iterator<Item = String> {
        self.targets().filter_map(|t| match t {
            Target::File(id) => Some(id.clone()),
            _ => None,
        })
    }

    fn points_to(&self, id: &str) -> bool {
        match &self.parsed {
            // 읽지 못한 문서는 글자로 찾는다
            Err(_) => self.text.contains(id),
            Ok(_) => self.files().any(|f| f == id),
        }
    }
}

fn hash(b: &[u8]) -> String {
    hex::encode(&Sha256::digest(b)[..8])
}

/// 블럭 하나의 내용 해시. 자리는 들어가지 않는다
pub fn rev_of(block: &Object) -> String {
    hash(serde_json::to_string(block).unwrap_or_default().as_bytes())
}

/// 페이지 제목과 아이콘의 해시
pub fn head_rev(p: &Page) -> String {
    hash(json!([p.title, p.icon]).to_string().as_bytes())
}

pub fn with_rev(block: &Object) -> Value {
    let mut b = block.clone();
    b.insert("rev".into(), json!(rev_of(block)));
    Value::Object(b)
}

pub struct Snapshot {
    pub commit: Option<String>,
    pub docs: BTreeMap<String, Arc<Doc>>,
    /// 문서가 아닌 파일
    pub other: Vec<String>,
    /// 검색에 쓰는 페이지마다 펼친 글. 파일 이름 목록이 같은 동안 쓴다
    plains: Mutex<Option<(u64, Arc<Plains>)>>,
}

/// 페이지 id → 펼친 글
type Plains = HashMap<String, Plain>;

/// 검색에 쓰는 페이지 하나의 글. 접은 글은 글자 수가 펼친 글과 같다
struct Plain {
    text: String,
    title: Vec<char>,
    body: Vec<char>,
}

/// 페이지 하나와 그것을 그리는 데 드는 것
pub struct View {
    pub page: Value,
    pub files: BTreeSet<String>,
    pub users: BTreeSet<i64>,
}

impl View {
    /// 블럭과 칸의 글이 가리키는 파일과 사용자
    fn gather<'a>(&mut self, values: impl Iterator<Item = &'a Value>) {
        for v in values {
            for piece in v.as_array().into_iter().flatten() {
                let file = piece.get("file").and_then(Value::as_str);
                self.files.extend(file.map(String::from));
                self.users.extend(piece.get("user").and_then(Value::as_i64));
            }
        }
    }
}

impl Snapshot {
    pub fn new(commit: Option<String>, files: Tree) -> Snapshot {
        let mut docs = BTreeMap::new();
        let mut other = vec![];
        for (path, bytes) in files {
            let text = bytes.and_then(|b| String::from_utf8(b).ok());
            match (paths::split(&path), text) {
                (Some((kind, id)), Some(text)) => {
                    let doc = Doc::new(kind, id, text);
                    docs.insert(path, Arc::new(doc));
                }
                _ => other.push(path),
            }
        }
        if !other.is_empty() {
            tracing::warn!("not documents: {}", other.join(", "));
        }
        Snapshot {
            commit,
            docs,
            other,
            plains: Mutex::new(None),
        }
    }

    /// 몇 문서만 바꾼 것. None 은 지운 것이다
    pub fn with(&self, changes: impl IntoIterator<Item = (String, Option<String>)>) -> Snapshot {
        let mut docs = self.docs.clone();
        for (path, text) in changes {
            match (text, paths::split(&path)) {
                (Some(text), Some((kind, id))) => {
                    if docs.get(&path).is_none_or(|d| d.text != text) {
                        let doc = Doc::new(kind, id, text);
                        docs.insert(path, Arc::new(doc));
                    }
                }
                _ => {
                    docs.remove(&path);
                }
            }
        }
        Snapshot {
            commit: self.commit.clone(),
            docs,
            other: self.other.clone(),
            plains: Mutex::new(None),
        }
    }

    /// 문서가 없는 때
    pub fn empty() -> Snapshot {
        Snapshot::new(None, Tree::new())
    }

    /// 같은 문서에 다른 커밋 번호
    pub fn at(&self, commit: Option<String>) -> Snapshot {
        Snapshot {
            commit,
            docs: self.docs.clone(),
            other: self.other.clone(),
            plains: Mutex::new(None),
        }
    }

    /// 글이 다른 문서의 경로. 한쪽에만 있는 것도 든다
    pub fn differ_from(&self, other: &Snapshot) -> BTreeSet<String> {
        let same = |a: &Arc<Doc>, b: &Arc<Doc>| Arc::ptr_eq(a, b) || a.text == b.text;
        let mut out: BTreeSet<String> = self
            .docs
            .iter()
            .filter(|(p, d)| other.docs.get(*p).is_none_or(|o| !same(d, o)))
            .map(|(p, _)| p.clone())
            .collect();
        out.extend(
            other
                .docs
                .keys()
                .filter(|p| !self.docs.contains_key(*p))
                .cloned(),
        );
        out
    }

    /// 저장소 전체 규칙에 어긋난 것
    pub fn problems(&self, known: &Known) -> Vec<String> {
        let mut errors = vec![];
        let mut all = BTreeMap::new();
        for (path, d) in &self.docs {
            match &d.parsed {
                Ok(p) => {
                    all.insert(path.as_str(), p);
                }
                Err(list) => errors.extend(list.iter().map(|e| format!("{path}: {e}"))),
            }
        }
        let complete = all.len() == self.docs.len();
        errors.extend(whole(&all, complete, &|p| self.docs.contains_key(p), known));
        errors.extend(super::check::sizes(
            self.docs.iter().map(|(p, d)| (p.as_str(), d.text.len())),
        ));
        errors
    }

    pub fn rev(&self) -> String {
        let mut h = Sha256::new();
        for (p, d) in &self.docs {
            h.update(p.as_bytes());
            h.update(d.rev.as_bytes());
        }
        hex::encode(&h.finalize()[..8])
    }

    /// 검사기의 base 로 쓰는 모양
    pub fn to_docs(&self) -> Docs {
        self.docs
            .iter()
            .map(|(p, d)| (p.clone(), d.text.clone()))
            .collect()
    }

    pub fn same_as(&self, docs: &Docs) -> bool {
        self.docs.len() == docs.len() && self.docs.iter().all(|(p, d)| docs.get(p) == Some(&d.text))
    }

    pub fn page(&self, id: &str) -> Option<&Page> {
        self.docs.get(&paths::page(id))?.page()
    }

    pub fn table(&self, id: &str) -> Option<&Table> {
        self.docs.get(&paths::table(id))?.table()
    }

    pub fn table_rev(&self, id: &str) -> Option<&str> {
        Some(self.docs.get(&paths::table(id))?.rev.as_str())
    }

    /// 화면에서 이 문서를 보는 페이지. 표는 그 표가 놓인 페이지
    pub fn home<'a>(&'a self, doc: &'a Doc) -> Option<&'a Doc> {
        match doc.kind {
            Kind::Page => Some(doc),
            Kind::Table => self.docs.values().map(Arc::as_ref).find(|d| {
                d.page().is_some_and(|p| {
                    p.blocks
                        .iter()
                        .any(|b| owned(b) == Some(("table", doc.id.as_str())))
                })
            }),
        }
    }

    /// 화면에 보일 이름
    pub fn title(&self, path: &str) -> Option<String> {
        let home = self.home(self.docs.get(path)?)?;
        Some(home.page()?.title.clone())
    }

    /// 이 문서들이 가리키지만 없는 파일
    pub fn missing_files<'a>(
        &self,
        paths: impl Iterator<Item = &'a String>,
        known: &Known,
    ) -> Vec<String> {
        let all: BTreeSet<String> = paths
            .filter_map(|p| self.docs.get(p))
            .flat_map(|d| d.files())
            .filter(|f| !known.files.contains(f))
            .collect();
        all.into_iter().collect()
    }

    pub fn uses_file(&self, id: &str) -> bool {
        self.docs.values().any(|d| d.points_to(id))
    }

    fn children(p: &Page) -> impl Iterator<Item = &str> {
        p.blocks
            .iter()
            .filter_map(owned)
            .filter(|(t, _)| *t == "page")
            .map(|(_, id)| id)
    }

    /// 홈에서 이 페이지의 부모까지
    fn ancestors(&self, id: &str) -> Vec<&str> {
        let mut out: Vec<&str> = vec![];
        let mut at = self.page(id).and_then(|p| p.parent.as_deref());
        while let Some(up) = at.filter(|up| *up != id && !out.contains(up)) {
            out.insert(0, up);
            at = self.page(up).and_then(|p| p.parent.as_deref());
        }
        out
    }

    /// root 이거나, 페이지 트리(부모의 page 블럭이나 표 칸이 가진 페이지)에서 root 아래인 페이지
    pub fn within(&self, root: &str, id: &str) -> bool {
        let mut at = id;
        let mut seen: Vec<&str> = vec![];
        while at != root {
            let Some(up) = self.page(at).and_then(|p| p.parent.as_deref()) else {
                return false;
            };
            let holds = self.page(up).is_some_and(|p| {
                Self::children(p).any(|c| c == at) || self.cell_children(p).iter().any(|c| c == at)
            });
            if !holds || seen.contains(&up) {
                return false;
            }
            seen.push(up);
            at = up;
        }
        true
    }

    /// 하위 페이지까지 공유한 root 로 열 수 있는 페이지: root 아래 페이지와, 그 페이지나 그 페이지에 놓인 표가
    /// 참조하는 페이지. 참조한 페이지의 하위 페이지와 참조는 넣지 않는다
    pub fn shared_from(&self, root: &str) -> HashSet<String> {
        let tree: Vec<&Doc> = self
            .docs
            .values()
            .filter(|d| d.kind == Kind::Page && self.within(root, &d.id))
            .map(Arc::as_ref)
            .collect();
        let mut out: HashSet<String> = tree.iter().map(|d| d.id.clone()).collect();
        for doc in tree {
            let tables = doc
                .page()
                .into_iter()
                .flat_map(|p| p.blocks.iter().filter_map(owned))
                .filter(|(t, _)| *t == "table")
                .filter_map(|(_, tid)| self.docs.get(&paths::table(tid)));
            for t in doc.targets().chain(tables.flat_map(|d| d.targets())) {
                if let Target::Page(p) = t
                    && self.page(p).is_some()
                {
                    out.insert(p.clone());
                }
            }
        }
        out
    }

    pub fn named(&self, id: &str) -> Value {
        let p = self.page(id);
        json!({
            "id": id,
            "title": p.map(|p| p.title.as_str()).unwrap_or(""),
            "icon": p.and_then(|p| p.icon.as_deref()),
        })
    }

    /// 페이지와 그 페이지에 놓인 표의 내용 해시
    pub fn page_rev(&self, id: &str) -> Option<String> {
        let doc = self.docs.get(&paths::page(id))?;
        let mut h = Sha256::new();
        h.update(doc.rev.as_bytes());
        for t in doc
            .page()
            .iter()
            .flat_map(|p| p.blocks.iter())
            .filter_map(owned)
        {
            if let ("table", tid) = t
                && let Some(d) = self.docs.get(&paths::table(tid))
            {
                h.update(d.rev.as_bytes());
            }
        }
        Some(hex::encode(&h.finalize()[..8]))
    }

    /// 페이지 트리. 맨 위는 `order` 의 순서이고 거기 없는 것은 이름순으로 뒤에 온다. 하위 페이지는 놓인 순서다
    pub fn tree(&self, order: &[String]) -> Value {
        json!({ "rev": self.rev(), "nodes": self.nodes(order) })
    }

    /// 이 페이지에 놓인 표의 칸이 가진 페이지. 트리에는 보이지 않는다
    fn cell_children(&self, p: &Page) -> Vec<String> {
        p.blocks
            .iter()
            .filter_map(owned)
            .filter(|(t, _)| *t == "table")
            .filter_map(|(_, id)| self.table(id))
            .flat_map(Table::children)
            .collect()
    }

    /// 부모의 page 블럭이나 표 칸이 가리키지 않는 페이지. 이름순
    pub fn roots(&self) -> Vec<&str> {
        let mut roots: Vec<&str> = self
            .docs
            .values()
            .filter(|d| d.kind == Kind::Page)
            .map(|d| d.id.as_str())
            .filter(|id| {
                let parent = self.page(id).and_then(|p| p.parent.as_deref());
                parent.is_none_or(|up| {
                    !self.page(up).is_some_and(|p| {
                        Self::children(p).any(|c| c == *id)
                            || self.cell_children(p).iter().any(|c| c == id)
                    })
                })
            })
            .collect();
        let title = |id: &str| {
            self.page(id)
                .map_or(String::new(), |p| p.title.to_lowercase())
        };
        roots.sort_by_key(|id| (title(id), id.to_string()));
        roots
    }

    pub fn nodes(&self, order: &[String]) -> Vec<Value> {
        let mut roots = self.roots();
        let at = |id: &str| order.iter().position(|o| o == id).unwrap_or(usize::MAX);
        roots.sort_by_key(|id| at(id));
        let mut seen = HashSet::new();
        let mut nodes: Vec<Value> = roots
            .into_iter()
            .filter_map(|id| self.node(id, &mut seen))
            .collect();
        // 표 칸이 가진 페이지와 그 아래는 트리에 두지 않는다
        let held: Vec<String> = self
            .docs
            .values()
            .filter_map(|d| d.page())
            .flat_map(|p| self.cell_children(p))
            .collect();
        for id in &held {
            if let Some(d) = self.docs.get(&paths::page(id)) {
                self.node(&d.id, &mut seen);
            }
        }
        // 서로를 부모로 적은 페이지도 빠뜨리지 않는다
        let ids = self
            .docs
            .values()
            .filter(|d| d.kind == Kind::Page)
            .map(|d| d.id.as_str());
        nodes.extend(ids.filter_map(|id| self.node(id, &mut seen)));
        nodes
    }

    fn node<'a>(&'a self, id: &'a str, seen: &mut HashSet<&'a str>) -> Option<Value> {
        let doc = self.docs.get(&paths::page(id))?;
        if !seen.insert(id) {
            return None;
        }
        let mut v = self.named(id);
        v["broken"] = json!(doc.page().is_none());
        v["head"] = json!(doc.page().map(head_rev));
        v["children"] = match doc.page() {
            Some(p) => Self::children(p)
                .filter_map(|c| self.node(c, seen))
                .collect(),
            None => json!([]),
        };
        Some(v)
    }

    /// 페이지 하나. 형식이 어긋났으면 blocks 가 null 이다
    pub fn view(&self, id: &str) -> Option<View> {
        let doc = self.docs.get(&paths::page(id))?;
        let mut v = self.named(id);
        v["rev"] = json!(self.page_rev(id));
        v["path"] = self
            .ancestors(id)
            .into_iter()
            .map(|a| self.named(a))
            .collect();
        let mut out = View {
            page: v,
            files: BTreeSet::new(),
            users: BTreeSet::new(),
        };
        let Some(page) = doc.page() else {
            out.page["blocks"] = Value::Null;
            return Some(out);
        };
        out.page["parent"] = json!(page.parent);
        out.page["head"] = json!(head_rev(page));
        out.page["blocks"] = page.blocks.iter().map(with_rev).collect();
        let mut tables = Map::new();
        let mut targets: Vec<&Target> = doc.targets().collect();
        for t in page.blocks.iter().filter_map(owned) {
            let ("table", tid) = t else { continue };
            let data = self
                .table(tid)
                .map(|t| json!({ "rev": self.table_rev(tid), "cols": t.cols, "rows": t.rows }));
            tables.insert(tid.into(), json!(data));
            if let Some(d) = self.docs.get(&paths::table(tid)) {
                targets.extend(d.targets());
            }
        }
        let mut pages = Map::new();
        for t in targets {
            match t {
                Target::Page(p) | Target::Child(p) => {
                    pages.insert(p.clone(), self.named(p));
                }
                Target::File(f) => {
                    out.files.insert(f.clone());
                }
                Target::User(u) => {
                    out.users.insert(*u);
                }
                Target::Table { .. } | Target::Memory(_) => {}
            }
        }
        out.page["tables"] = Value::Object(tables);
        out.page["pages"] = Value::Object(pages);
        Some(out)
    }

    /// 홈에서 보는 모든 페이지의 앞부분
    pub fn previews(&self) -> View {
        let mut out = View {
            page: Value::Null,
            files: BTreeSet::new(),
            users: BTreeSet::new(),
        };
        let mut pages = Map::new();
        for d in self.docs.values() {
            let Some(page) = d.page() else { continue };
            let blocks: Vec<&Object> = page
                .blocks
                .iter()
                .filter(|b| kind_of(b) != "text" || !content::list(b, "c").is_empty())
                .take(PREVIEW_BLOCKS)
                .collect();
            let mut tables = Map::new();
            for b in &blocks {
                out.gather(b.values());
                let file = b.get("file").and_then(Value::as_str);
                out.files.extend(file.map(String::from));
                let Some(("table", id)) = owned(b) else {
                    continue;
                };
                let data = self.table(id).map(|t| {
                    let rows = &t.rows[..t.rows.len().min(PREVIEW_ROWS)];
                    rows.iter().for_each(|r| out.gather(r.values()));
                    let sums: Map<String, Value> = t
                        .cols
                        .iter()
                        .filter(|c| type_of(c) == "money")
                        .filter_map(id_of)
                        .map(|c| (c.to_string(), sum(t.rows.iter().filter_map(|r| r.get(c)))))
                        .collect();
                    json!({ "cols": t.cols, "rows": rows, "sums": sums })
                });
                tables.insert(id.into(), json!(data));
            }
            let mut v = self.named(&d.id);
            v["blocks"] = blocks.into_iter().map(with_rev).collect();
            v["tables"] = Value::Object(tables);
            pages.insert(d.id.clone(), v);
        }
        out.page = json!({ "rev": self.rev(), "pages": pages });
        out
    }

    /// 페이지와 그 페이지에 놓인 표 가운데 마지막으로 고친 때
    pub fn touched(&self, id: &str, times: &Times) -> Option<i64> {
        let page = self.page(id)?;
        let tables = page
            .blocks
            .iter()
            .filter_map(owned)
            .filter(|(t, _)| *t == "table")
            .map(|(_, t)| paths::table(t));
        std::iter::once(paths::page(id))
            .chain(tables)
            .filter_map(|p| times.get(&p).copied())
            .max()
    }

    /// 검색에 쓰는 글자만. 블럭 하나, 행 하나가 한 줄이다
    fn plain(&self, page: &Page, files: &HashMap<String, String>) -> String {
        let title = |id: &str| self.page(id).map(|p| p.title.clone());
        let file = |id: &str| files.get(id).cloned();
        let text = |list: &[Value]| content::plain(list, &title, &file).replace('\n', " ");
        let mut lines = vec![];
        for b in &page.blocks {
            match owned(b) {
                Some(("table", id)) => {
                    let Some(t) = self.table(id) else { continue };
                    lines.extend(t.rows.iter().map(|r| {
                        let words: Vec<String> = t
                            .cols
                            .iter()
                            .filter_map(|c| cell_text(c, r.get(id_of(c)?)?, &text))
                            .collect();
                        words.join(", ")
                    }));
                }
                Some(_) => {}
                None if kind_of(b) == "pageref" => {}
                None if kind_of(b) == "file" => {
                    let name = b.get("file").and_then(Value::as_str).and_then(file);
                    lines.extend(name);
                }
                None => lines.push(text(content::list(b, "c"))),
            }
        }
        lines.join("\n")
    }

    /// 띄어 쓴 낱말이 모두 들어 있는 페이지. 제목에서 찾은 것이 먼저다. 파일은 files(id → 이름)의 이름으로 찾는다
    pub fn search(&self, query: &str, files: &HashMap<String, String>) -> Vec<Value> {
        let mut hits: Vec<(bool, String, &str, Value)> = self
            .hits(query, files)
            .into_iter()
            .map(|h| {
                let mut v = self.named(h.id);
                v["snippet"] = json!(h.at.map(|i| snippet(&h.plain, i)));
                (h.in_title, h.title.to_lowercase(), h.id, v)
            })
            .collect();
        hits.sort_by_key(|(in_title, title, id, _)| (!*in_title, title.clone(), id.to_string()));
        hits.into_iter().take(SEARCH_LIMIT).map(|h| h.3).collect()
    }

    /// 낱말이 모두 들어 있는 페이지의 id 전부. 개수를 자르지 않는다. 트리를 거를 때 쓴다
    pub fn matching(&self, query: &str, files: &HashMap<String, String>) -> Vec<String> {
        let mut ids: Vec<String> = self
            .hits(query, files)
            .into_iter()
            .map(|h| h.id.to_string())
            .collect();
        ids.sort();
        ids
    }

    fn hits<'a>(&'a self, query: &str, files: &HashMap<String, String>) -> Vec<Hit<'a>> {
        let words: Vec<Vec<char>> = paths::nfc(query).split_whitespace().map(fold).collect();
        if words.is_empty() {
            return vec![];
        }
        let plains = self.plains(files);
        let mut out = vec![];
        for d in self.docs.values() {
            let (Some(page), Some(p)) = (d.page(), plains.get(&d.id)) else {
                continue;
            };
            let in_title = words.iter().all(|w| find(&p.title, w).is_some());
            let found = words
                .iter()
                .all(|w| find(&p.title, w).is_some() || find(&p.body, w).is_some());
            if !found {
                continue;
            }
            let at = words.iter().find_map(|w| find(&p.body, w));
            out.push(Hit {
                id: &d.id,
                title: &page.title,
                in_title,
                plain: at.map(|_| p.text.chars().collect()).unwrap_or_default(),
                at,
            });
        }
        out
    }

    /// 페이지마다 펼친 글. 처음 찾을 때 만들어 이 시점의 문서와 함께 둔다
    fn plains(&self, files: &HashMap<String, String>) -> Arc<Plains> {
        let key = files_key(files);
        let mut cache = self.plains.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, p)) = cache.as_ref()
            && *k == key
        {
            return p.clone();
        }
        let list: Plains = self
            .docs
            .values()
            .filter_map(|d| {
                let page = d.page()?;
                let text = self.plain(page, files);
                let body = fold(&text);
                let plain = Plain {
                    title: fold(&page.title),
                    body,
                    text,
                };
                Some((d.id.clone(), plain))
            })
            .collect();
        let list = Arc::new(list);
        *cache = Some((key, list.clone()));
        list
    }
}

/// 파일 이름 목록의 지문. 순서와 상관없다
fn files_key(files: &HashMap<String, String>) -> u64 {
    files.iter().fold(files.len() as u64, |sum, pair| {
        let mut h = DefaultHasher::new();
        pair.hash(&mut h);
        sum.wrapping_add(h.finish())
    })
}

/// 찾은 페이지 하나
struct Hit<'a> {
    id: &'a str,
    title: &'a str,
    in_title: bool,
    plain: Vec<char>,
    /// 본문에서 찾은 자리
    at: Option<usize>,
}

/// 숫자 칸의 합. 모두 정수면 정수로, 소수가 있으면 소수 자리를 다듬어 더한다
fn sum<'a>(cells: impl Iterator<Item = &'a Value>) -> Value {
    let cells: Vec<&Value> = cells.filter(|v| v.is_number()).collect();
    if cells.iter().all(|v| v.is_i64()) {
        return json!(cells.iter().filter_map(|v| v.as_i64()).sum::<i64>());
    }
    let scale = 10f64.powi(super::values::DECIMALS);
    let n: f64 = cells.iter().filter_map(|v| v.as_f64()).sum();
    json!((n * scale).round() / scale)
}

/// 날짜와 상태는 화면에 다른 글자로 보인다
fn cell_text(col: &Object, v: &Value, text: &dyn Fn(&[Value]) -> String) -> Option<String> {
    match type_of(col) {
        "content" => Some(text(v.as_array()?)),
        "money" => Some(v.to_string()),
        "kind" => content::list(col, "kinds")
            .iter()
            .find(|k| k["id"] == *v)
            .and_then(|k| k["name"].as_str().map(String::from)),
        _ => None,
    }
}

/// 글자 수가 바뀌지 않게 한 글자씩 소문자로
pub(crate) fn fold(s: &str) -> Vec<char> {
    s.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

pub(crate) fn find(hay: &[char], needle: &[char]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// 찾은 자리가 든 줄에서 앞뒤를 자른 것
pub(crate) fn snippet(text: &[char], at: usize) -> String {
    let line = text[..at]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |i| i + 1);
    let start = line.max(at.saturating_sub(20));
    let end = (at + 60).min(text.len());
    let body: String = text[start..end].iter().collect();
    let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = if start > line { "..." } else { "" };
    let tail = if end < text.len() { "..." } else { "" };
    format!("{head}{body}{tail}")
}

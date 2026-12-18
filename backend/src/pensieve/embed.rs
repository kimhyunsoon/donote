//! Pensieve 뜻 찾기: 로컬 다국어 임베딩 모델(multilingual-e5, ONNX)로 기억과 질의를 벡터로 만든다.
//! 모델 폴더가 없거나 `PENSIEVE_EMBED=off` 면 아무것도 하지 않고 찾기는 낱말로만 한다.
//! 기억의 벡터는 뒤에서 채우고, 지금 모델의 벡터가 모두 찬 뒤에만 찾기에 쓴다
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

use super::body;
use crate::core::db;

mod tok;

/// 모델 폴더: model.onnx, tokenizer.json, libonnxruntime.so, name(모델 이름 한 줄)
const DIR_DEFAULT: &str = "/app/model";
/// 질의 하나에 쓰는 스레드. NUC(4코어 8스레드)에서 2 면 p95 약 5ms
const THREADS: usize = 2;
/// 뒤에서 기억을 벡터로 만드는 중이면 이만큼만 기다리고 낱말 찾기로 답한다
const QUERY_WAIT: Duration = Duration::from_millis(100);
/// 질의는 짧고 기억은 제목, keys, 본문 앞부분만 본다
const QUERY_TOKENS: usize = 128;
const PASSAGE_TOKENS: usize = 512;
const BODY_CHARS: usize = 800;
/// 빈 벡터를 찾는 간격과 한 번에 채우는 수
const FILL_EVERY: Duration = Duration::from_secs(10);
const FILL_BATCH: usize = 16;

pub struct Model {
    sess: Mutex<Session>,
    tok: tok::Tok,
    token_types: bool,
    pub name: String,
}

static MODEL: OnceLock<Model> = OnceLock::new();
/// 지금 모델의 벡터가 모든 기억에 찼다
static READY: AtomicBool = AtomicBool::new(false);

fn off() -> bool {
    std::env::var("PENSIEVE_EMBED").is_ok_and(|v| v == "off")
}

fn dir() -> String {
    std::env::var("PENSIEVE_MODEL_DIR").unwrap_or_else(|_| DIR_DEFAULT.into())
}

/// 모델을 띄우고 뒤에서 벡터를 채운다. 기동을 늦추지 않게 따로 스레드에서 한다
pub fn start() {
    if off() {
        tracing::info!("pensieve 뜻 찾기 꺼짐");
        return;
    }
    let dir = dir();
    if !std::path::Path::new(&dir).join("model.onnx").exists() {
        tracing::info!("pensieve 뜻 찾기 모델 없음");
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("pv-embed".into())
        .spawn(move || {
            if let Err(e) = load(&dir) {
                tracing::warn!("pensieve 뜻 찾기 모델을 띄우지 못함: {e}");
                return;
            }
            loop {
                match fill(FILL_BATCH) {
                    Ok(0) => std::thread::sleep(FILL_EVERY),
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!("pensieve 벡터 채우기 실패: {e}");
                        std::thread::sleep(FILL_EVERY);
                    }
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("pensieve 뜻 찾기 스레드를 띄우지 못함: {e}");
    }
}

/// 모델을 띄운다(이미 떴으면 그대로). 평가와 시험은 이것과 `fill_all` 을 직접 부른다
pub fn load(dir: &str) -> Result<(), String> {
    // ONNX Runtime 환경은 프로세스에 하나라 띄우기를 한 번에 하나만 한다
    static LOADING: Mutex<()> = Mutex::new(());
    let _one = LOADING.lock().unwrap_or_else(|p| p.into_inner());
    if MODEL.get().is_some() {
        return Ok(());
    }
    let p = std::path::Path::new(dir);
    let started = Instant::now();
    let name = std::fs::read_to_string(p.join("name"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "e5".into());
    let tok = tok::Tok::from_json(
        &std::fs::read_to_string(p.join("tokenizer.json")).map_err(|e| e.to_string())?,
    )?;
    let env = ort::init_from(p.join("libonnxruntime.so"))
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    let e = |e: ort::Error<_>| e.to_string();
    let sess = Session::builder(&env)
        .map_err(|e| e.to_string())?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(e)?
        .with_intra_threads(THREADS)
        .map_err(e)?
        .with_inter_threads(1)
        .map_err(e)?
        .commit_from_file(p.join("model.onnx"))
        .map_err(|e| e.to_string())?;
    let token_types = sess.inputs().iter().any(|i| i.name() == "token_type_ids");
    let _ = MODEL.set(Model {
        sess: Mutex::new(sess),
        tok,
        token_types,
        name,
    });
    tracing::info!(
        "pensieve 뜻 찾기 모델 {} 띄움({}ms)",
        model().map_or("", |m| &m.name),
        started.elapsed().as_millis()
    );
    Ok(())
}

fn model() -> Option<&'static Model> {
    MODEL.get()
}

/// 찾기에 쓸 모델 이름. 벡터가 모두 차기 전에는 없다
pub fn ready() -> Option<&'static str> {
    READY
        .load(Ordering::Relaxed)
        .then(|| model().map(|m| m.name.as_str()))
        .flatten()
}

impl Model {
    fn run(&self, sess: &mut Session, text: &str, max: usize) -> Result<Vec<f32>, String> {
        let ids: Vec<i64> = self
            .tok
            .encode(text, max)
            .iter()
            .map(|&x| i64::from(x))
            .collect();
        let n = ids.len();
        let shape = [1usize, n];
        let e = |e: ort::Error| e.to_string();
        let ids = Tensor::from_array((shape, ids)).map_err(e)?;
        let mask = Tensor::from_array((shape, vec![1i64; n])).map_err(e)?;
        let out = if self.token_types {
            let tt = Tensor::from_array((shape, vec![0i64; n])).map_err(e)?;
            sess.run(ort::inputs![
                "input_ids" => ids,
                "attention_mask" => mask,
                "token_type_ids" => tt,
            ])
        } else {
            sess.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask])
        }
        .map_err(e)?;
        let (sh, data) = out[0].try_extract_tensor::<f32>().map_err(e)?;
        let d = usize::try_from(sh[2]).map_err(|e| e.to_string())?;
        // 토큰 평균을 길이 1 로
        let mut v = vec![0f32; d];
        for t in 0..n {
            for (j, x) in v.iter_mut().enumerate() {
                *x += data[t * d + j];
            }
        }
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
        Ok(v.into_iter().map(|x| x / norm).collect())
    }
}

/// 질의 벡터. 찾기에 쓸 수 없거나(모델 없음, 벡터 채우는 중) 오래 기다려야 하면 None.
/// DB 연결을 잡기 전에 부른다
pub fn query(text: &str) -> Option<Vec<f32>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    ready()?;
    let m = model()?;
    let mut sess = wait(m)?;
    m.run(&mut sess, &format!("query: {text}"), QUERY_TOKENS)
        .map_err(|e| tracing::warn!("pensieve 질의 벡터 실패: {e}"))
        .ok()
}

/// 새로 쓰는 기억의 벡터(쓰기 인자의 title, keys, body). similar 에 쓰고 DB 연결을 잡기 전에 부른다
pub fn passage_of(args: &serde_json::Value) -> Option<Vec<f32>> {
    ready()?;
    let m = model()?;
    let title = args.get("title")?.as_str()?;
    let keys = args
        .get("keys")
        .map(ToString::to_string)
        .unwrap_or_default();
    let body = args.get("body").map(ToString::to_string);
    let text = passage(title, &keys, body.as_deref());
    let mut sess = wait(m)?;
    m.run(&mut sess, &text, PASSAGE_TOKENS)
        .map_err(|e| tracing::warn!("pensieve 기억 벡터 실패: {e}"))
        .ok()
}

/// 세션을 잡는다. 뒤에서 기억을 벡터로 만드는 중이면 QUERY_WAIT 만 기다린다
fn wait(m: &Model) -> Option<std::sync::MutexGuard<'_, Session>> {
    let until = Instant::now() + QUERY_WAIT;
    loop {
        match m.sess.try_lock() {
            Ok(s) => return Some(s),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return None,
        }
    }
}

/// 기억을 벡터로 만들 글: 제목, keys, 본문 앞부분
fn passage(title: &str, keys: &str, body_json: Option<&str>) -> String {
    let keys: Vec<String> = serde_json::from_str(keys).unwrap_or_default();
    let text = body::plain(&body::load(body_json));
    let front: String = text.chars().take(BODY_CHARS).collect();
    format!("passage: {title}\n{}\n{front}", keys.join(" "))
}

fn digest(text: &str) -> String {
    hex::encode(&Sha256::digest(text.as_bytes())[..16])
}

/// 벡터가 없거나 기억이 바뀐 것을 `batch` 개까지 채우고 채운 수를 돌려준다.
/// 0 이면 모두 찬 것이라 찾기에 쓰기 시작하고 다른 모델의 벡터를 지운다
pub fn fill(batch: usize) -> Result<usize, String> {
    let Some(m) = model() else { return Ok(0) };
    let e = |e: rusqlite::Error| e.to_string();
    let todo: Vec<(String, i64, String, Option<String>)> = {
        let c = db::conn();
        let mut stmt = c
            .prepare_cached(
                "SELECT e.id, e.rev, e.title, e.keys, e.body, v.hash FROM pv_entries e \
                 LEFT JOIN pv_vecs v ON v.entry_id = e.id AND v.model = ?1 \
                 WHERE v.rev IS NULL OR v.rev != e.rev LIMIT ?2",
            )
            .map_err(e)?;
        stmt.query_map(params![m.name, batch as i64], |r| {
            let text = passage(
                &r.get::<_, String>(2)?,
                &r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?.as_deref(),
            );
            Ok((r.get(0)?, r.get(1)?, text, r.get(5)?))
        })
        .map_err(e)?
        .collect::<Result<_, _>>()
        .map_err(e)?
    };
    if todo.is_empty() {
        if !READY.swap(true, Ordering::Relaxed) {
            let c = db::conn();
            c.execute("DELETE FROM pv_vecs WHERE model != ?1", params![m.name])
                .map_err(e)?;
            tracing::info!("pensieve 뜻 찾기 켜짐");
        }
        return Ok(0);
    }
    let mut made: Vec<(String, i64, String, Option<Vec<u8>>)> = vec![];
    for (id, rev, text, old) in todo {
        let hash = digest(&text);
        // 글이 그대로면(기한, 상태만 바뀜) rev 만 맞춘다
        if old.as_deref() == Some(hash.as_str()) {
            made.push((id, rev, hash, None));
            continue;
        }
        let got = {
            let mut sess = m.sess.lock().unwrap_or_else(|p| p.into_inner());
            m.run(&mut sess, &text, PASSAGE_TOKENS)
        };
        // 만들지 못한 기억은 빈 벡터로 두어 채우기를 막지 않는다(뜻으로는 안 잡히고, 고치면 다시 만든다)
        let bytes: Vec<u8> = match got {
            Ok(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Err(e) => {
                tracing::warn!("pensieve 기억 {id} 벡터 실패: {e}");
                vec![]
            }
        };
        made.push((id, rev, hash, Some(bytes)));
    }
    let n = made.len();
    let c = db::conn();
    for (id, rev, hash, bytes) in made {
        match bytes {
            Some(b) => c.execute(
                "INSERT INTO pv_vecs (entry_id, model, rev, hash, vec) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (entry_id, model) DO UPDATE SET rev = ?3, hash = ?4, vec = ?5",
                params![id, m.name, rev, hash, b],
            ),
            None => c.execute(
                "UPDATE pv_vecs SET rev = ?3 WHERE entry_id = ?1 AND model = ?2",
                params![id, m.name, rev],
            ),
        }
        .map_err(e)?;
    }
    Ok(n)
}

/// 빈 벡터를 모두 채운다(평가와 시험)
pub fn fill_all() -> Result<(), String> {
    while fill(64)? > 0 {}
    Ok(())
}

/// 이 기억들의 지금 모델 벡터
pub fn vectors(c: &Connection, model: &str, ids: &HashSet<&str>) -> HashMap<String, Vec<f32>> {
    let mut out = HashMap::new();
    let list = serde_json::Value::from(ids.iter().copied().collect::<Vec<_>>()).to_string();
    let Ok(mut stmt) = c.prepare_cached(
        "SELECT v.entry_id, v.vec FROM json_each(?2) j \
         JOIN pv_vecs v ON v.entry_id = j.value AND v.model = ?1",
    ) else {
        return out;
    };
    let Ok(rows) = stmt.query_map(params![model, list], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
    }) else {
        return out;
    };
    for (id, b) in rows.flatten().filter(|x| !x.1.is_empty()) {
        let v = b
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| f32::from_le_bytes(*x))
            .collect();
        out.insert(id, v);
    }
    out
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

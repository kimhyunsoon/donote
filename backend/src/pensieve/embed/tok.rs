// XLM-R(multilingual-e5) 토크나이저: tokenizer.json 의 Precompiled 정규화, 공백 합치기, Metaspace, Unigram Viterbi.
// tokenizers crate 의 Unigram 은 낱말 25만 개를 바이트 트리로 펼쳐 약 280MB 를 쥐어서 해시 표로 찾는다.
use spm_precompiled::Precompiled;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

pub struct Tok {
    ids: HashMap<Box<str>, u32>,
    scores: Vec<f32>,
    unk_score: f64,
    max_bytes: usize,
    pre: Precompiled,
}

const BOS: u32 = 0;
const EOS: u32 = 2;
const UNK: u32 = 3;

impl Tok {
    pub fn from_json(text: &str) -> Result<Tok, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let cmap = v["normalizer"]["normalizers"]
            .as_array()
            .and_then(|a| a.iter().find(|n| n["type"] == "Precompiled"))
            .and_then(|n| n["precompiled_charsmap"].as_str())
            .ok_or("charsmap")?;
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(cmap)
            .map_err(|e| e.to_string())?;
        let pre = Precompiled::from(&bytes).map_err(|e| format!("{e:?}"))?;
        let vocab = v["model"]["vocab"].as_array().ok_or("vocab")?;
        let mut ids = HashMap::with_capacity(vocab.len());
        let mut scores = Vec::with_capacity(vocab.len());
        let (mut min, mut max_bytes) = (f64::MAX, 0);
        for (i, p) in vocab.iter().enumerate() {
            let s = p[0].as_str().ok_or("piece")?;
            let sc = p[1].as_f64().ok_or("score")?;
            min = min.min(sc);
            max_bytes = max_bytes.max(s.len());
            ids.insert(s.into(), i as u32);
            scores.push(sc as f32);
        }
        // 특수 토큰은 글 안에서 맞추지 않는다
        for s in ["<s>", "<pad>", "</s>", "<unk>", "<mask>"] {
            ids.remove(s);
        }
        ids.shrink_to_fit();
        Ok(Tok {
            ids,
            scores,
            unk_score: min - 10.0,
            max_bytes,
            pre,
        })
    }

    fn normalize(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for g in text.graphemes(true) {
            if g.len() < 6
                && let Some(n) = self.pre.transform(g)
            {
                out.push_str(n);
                continue;
            }
            for (i, c) in g.char_indices() {
                let part = &g[i..i + c.len_utf8()];
                match self.pre.transform(part) {
                    Some(n) => out.push_str(n),
                    None => out.push(c),
                }
            }
        }
        // 공백 두 개 이상은 하나로
        let mut s = String::with_capacity(out.len());
        let mut prev = false;
        for c in out.chars() {
            if c == ' ' {
                if !prev {
                    s.push(c);
                }
                prev = true;
            } else {
                s.push(c);
                prev = false;
            }
        }
        s
    }

    fn viterbi(&self, w: &str, out: &mut Vec<u32>) {
        let n = w.len();
        // (점수, 시작, id)
        let mut best: Vec<(f64, usize, u32)> = vec![(f64::NEG_INFINITY, usize::MAX, 0); n + 1];
        best[0].0 = 0.0;
        let mut st = 0;
        while st < n {
            let base = best[st].0;
            let mblen = w[st..].chars().next().unwrap().len_utf8();
            let mut single = false;
            let mut end = st;
            for c in w[st..].chars() {
                end += c.len_utf8();
                if end - st > self.max_bytes {
                    break;
                }
                if let Some(&id) = self.ids.get(&w[st..end]) {
                    let sc = base + self.scores[id as usize] as f64;
                    if best[end].1 == usize::MAX || sc > best[end].0 {
                        best[end] = (sc, st, id);
                    }
                    if end - st == mblen {
                        single = true;
                    }
                }
            }
            if !single {
                let e = st + mblen;
                let sc = base + self.unk_score;
                if best[e].1 == usize::MAX || sc > best[e].0 {
                    best[e] = (sc, st, UNK);
                }
            }
            st += mblen;
        }
        let mut rev = vec![];
        let mut e = n;
        while e > 0 {
            let (_, s, id) = best[e];
            // 이어진 모르는 글자는 하나로
            if !(id == UNK && rev.last() == Some(&UNK)) {
                rev.push(id);
            }
            e = s;
        }
        out.extend(rev.into_iter().rev());
    }

    pub fn encode(&self, text: &str, max: usize) -> Vec<u32> {
        let norm = self.normalize(text).replace(' ', "\u{2581}");
        if norm.is_empty() {
            return vec![BOS, EOS];
        }
        let s = if norm.starts_with('\u{2581}') {
            norm
        } else {
            format!("\u{2581}{norm}")
        };
        let mut ids = vec![BOS];
        let mut starts: Vec<usize> = s.match_indices('\u{2581}').map(|(i, _)| i).collect();
        if starts.first() != Some(&0) {
            starts.insert(0, 0);
        }
        for (k, &a) in starts.iter().enumerate() {
            let b = starts.get(k + 1).copied().unwrap_or(s.len());
            if a < b {
                self.viterbi(&s[a..b], &mut ids);
            }
        }
        ids.truncate(max - 1);
        ids.push(EOS);
        ids
    }
}

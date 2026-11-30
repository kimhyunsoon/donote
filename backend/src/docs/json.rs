//! 같은 키가 두 번 나오면 거부하는 JSON 읽기와, 항목을 한 줄로 쓰는 JSON 쓰기
use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict(Value::Bool(v)))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Strict, E> {
        Ok(Strict(
            Number::from_f64(v).map_or(Value::Null, Value::Number),
        ))
    }
    fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict(Value::String(v.to_string())))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut out = vec![];
        while let Some(Strict(v)) = seq.next_element()? {
            out.push(v);
        }
        Ok(Strict(Value::Array(out)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut out = Map::new();
        while let Some(k) = map.next_key::<String>()? {
            let Strict(v) = map.next_value()?;
            if out.contains_key(&k) {
                return Err(A::Error::custom(format!("키 {k} 가 두 번 나와요")));
            }
            out.insert(k, v);
        }
        Ok(Strict(Value::Object(out)))
    }
}

pub fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Strict>(text)
        .map(|s| s.0)
        .map_err(|e| format!("JSON 문법 오류: {e}"))
}

pub fn parse_object(text: &str) -> Result<Map<String, Value>, String> {
    match parse(text)? {
        Value::Object(m) => Ok(m),
        _ => Err("맨 바깥은 객체({ })여야 해요".into()),
    }
}

/// `{"a": 1, "b": [2, 3]}` 처럼 한 줄
pub fn inline(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(inline).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{}: {}", Value::from(k.as_str()), inline(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        v => v.to_string(),
    }
}

/// 맨 바깥 키는 줄을 나누고, 배열은 항목 하나가 한 줄이다
pub fn document(m: &Map<String, Value>) -> String {
    let lines: Vec<String> = m
        .iter()
        .map(|(k, v)| {
            let key = Value::from(k.as_str());
            match v {
                Value::Array(a) if !a.is_empty() => {
                    let items: Vec<String> =
                        a.iter().map(|i| format!("    {}", inline(i))).collect();
                    format!("  {key}: [\n{}\n  ]", items.join(",\n"))
                }
                v => format!("  {key}: {}", inline(v)),
            }
        })
        .collect();
    format!("{{\n{}\n}}\n", lines.join(",\n"))
}

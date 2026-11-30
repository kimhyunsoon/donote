//! donote-agent: claude 를 정해진 옵션으로만 실행하는 작은 서버. DB 와 문서 원본을 모른다
mod claude;
mod server;

use std::path::PathBuf;

pub use server::serve;

pub struct Options {
    pub port: u16,
    pub token: String,
    pub bin: PathBuf,
    /// 문서 사본(`docs`)과 조사용 빈 폴더(`research`)가 있는 곳
    pub work: PathBuf,
    pub rules: PathBuf,
    pub model: String,
    /// 실행 하나의 시간 제한(초). backend 가 죽어 중단 요청이 오지 않을 때를 위한 것이다
    pub seconds: u64,
}

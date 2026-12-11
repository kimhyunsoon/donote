use std::sync::LazyLock;

use crate::core::config as c;
use crate::core::webpush::Vapid;

// 개인용 단일 서버 전제라 바뀔 일 없는 값은 상수로 고정한다
// 포트는 다른 do 앱(43xx, 45xx, 46xx, 47xx)과 겹치지 않는 44xx 를 쓴다
const PORT: u16 = 4446;
pub const HOST: &str = "0.0.0.0";

const AGENT_URL: &str = "http://127.0.0.1:4448";
const JOB_SECONDS: u64 = 600;
const COMMIT_SECONDS: u64 = 30;
const SOCKET_SECONDS: u64 = 30;
const MENTION_MS: u64 = 5000;
const PUSH_MS: u64 = 4000;

pub struct Config {
    pub port: u16,
    pub data_dir: String,
    pub session_secret: String,
    pub initial_username: Option<String>,
    pub initial_password: Option<String>,
    pub agent_url: String,
    /// 실행기와 함께 쓰는 비밀값. 없으면 요청을 처리하지 못한다
    pub agent_token: Option<String>,
    /// 실행기와 함께 보는 문서 사본의 자리
    pub work_dir: String,
    /// 작업 하나의 시간 제한(초)
    pub job_seconds: u64,
    /// 편집이 이만큼(초) 멈추면 커밋한다
    pub commit_seconds: u64,
    /// 소켓이 이어져 있는지 이만큼(초)마다 확인한다
    pub socket_seconds: u64,
    /// 부른 글을 고치지 않은 지 이만큼(ms) 지나면 알린다
    pub mention_ms: u64,
    /// 열린 화면이 알림을 봤다고 답할 때까지 푸시를 기다리는 시간(ms)
    pub push_ms: u64,
    /// 없으면 푸시를 보내지 않는다
    pub vapid: Option<Vapid>,
    /// 문서를 백업할 git 저장소. 없으면 백업하지 않는다
    pub backup_url: Option<String>,
    /// 백업에 쓰는 ssh 열쇠(`id_ed25519`)와 `known_hosts` 가 있는 폴더
    pub backup_ssh_dir: Option<String>,
    /// 외부 AI 가 MCP 로 붙을 때 쓰는 키. 없으면 MCP 요청을 받지 않는다
    pub mcp_key: Option<String>,
}

pub static CONFIG: LazyLock<Config> = LazyLock::new(|| {
    // 데이터 디렉토리(SQLite, 세션 비밀값)는 도커에서만 /data 로 주입한다
    let data_dir = c::data_dir();
    std::fs::create_dir_all(&data_dir).expect("data dir");
    Config {
        port: c::port(PORT),
        // 세션 비밀값은 최초 기동 시 만들어 데이터 디렉토리에 보관한다
        session_secret: c::load_secret_file(&data_dir, ".session-secret", 48),
        initial_username: c::env_nonempty("INITIAL_USERNAME"),
        initial_password: c::env_nonempty("INITIAL_PASSWORD"),
        agent_url: c::env_nonempty("AGENT_URL").unwrap_or_else(|| AGENT_URL.into()),
        agent_token: c::env_nonempty("AGENT_TOKEN"),
        work_dir: absolute(
            c::env_nonempty("WORK_DIR").unwrap_or_else(|| format!("{data_dir}/work")),
        ),
        job_seconds: c::env_nonempty("JOB_SECONDS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(JOB_SECONDS),
        commit_seconds: c::env_nonempty("COMMIT_SECONDS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(COMMIT_SECONDS),
        socket_seconds: c::env_nonempty("SOCKET_SECONDS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(SOCKET_SECONDS),
        mention_ms: c::env_nonempty("MENTION_MS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(MENTION_MS),
        push_ms: c::env_nonempty("PUSH_MS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(PUSH_MS),
        vapid: vapid(),
        backup_url: c::env_nonempty("BACKUP_URL"),
        backup_ssh_dir: c::env_nonempty("BACKUP_SSH_DIR"),
        mcp_key: c::env_nonempty("MCP_KEY"),
        data_dir,
    }
});

/// 셋 다 있어야 쓴다
fn vapid() -> Option<Vapid> {
    Some(Vapid {
        public_key: c::env_nonempty("VAPID_PUBLIC_KEY")?,
        private_key: c::env_nonempty("VAPID_PRIVATE_KEY")?,
        subject: c::env_nonempty("VAPID_SUBJECT")?,
    })
}

/// 실행기가 알려 주는 경로와 견줄 수 있게 한다
fn absolute(path: String) -> String {
    match std::path::absolute(&path) {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(_) => path,
    }
}

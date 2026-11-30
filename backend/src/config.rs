use std::sync::LazyLock;

use crate::core::config as c;

// 개인용 단일 서버 전제라 바뀔 일 없는 값은 상수로 고정한다
// 포트는 다른 do 앱(43xx, 45xx, 46xx, 47xx)과 겹치지 않는 44xx 를 쓴다
const PORT: u16 = 4446;
pub const HOST: &str = "0.0.0.0";

pub struct Config {
    pub port: u16,
    pub data_dir: String,
    pub session_secret: String,
    pub initial_username: Option<String>,
    pub initial_password: Option<String>,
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
        data_dir,
    }
});

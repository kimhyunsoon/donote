use crate::config::CONFIG;
use crate::core::app::App;
use crate::core::{config, db, password, session};
use crate::{backup, files, notices, params, pending, routes, store};

// users 테이블이 비어 있으면 env 의 초기 계정을 만든다
async fn initial_user() -> db::Result<()> {
    let count = {
        let c = db::conn();
        db::get(&c, "SELECT COUNT(*) AS c FROM users", params![])?
            .and_then(|r| db::int(&r, "c"))
            .unwrap_or(0)
    };
    if count > 0 {
        return Ok(());
    }
    let (Some(u), Some(p)) = (&CONFIG.initial_username, &CONFIG.initial_password) else {
        return Ok(());
    };
    let hash = password::hash(p.clone()).await;
    let c = db::conn();
    db::run(
        &c,
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![u.clone(), hash, u.clone()],
    )?;
    Ok(())
}

/// DB 와 문서 저장소 준비부터 라우트 등록까지. 서버와 통합 시험이 같은 앱을 쓴다
pub async fn app() -> db::Result<App> {
    crate::db::open()?;
    crate::db::migrate()?;
    initial_user().await?;
    crate::pensieve::store::own_layer(&db::conn(), &CONFIG.pensieve_all_owner)
        .map_err(|e| db::DbError::msg(e.to_string()))?;
    let marked = crate::pensieve::store::mark_house(&db::conn()).map_err(|e| match e {
        crate::pensieve::store::Error::Db(e) => e,
        crate::pensieve::store::Error::Bad(m) | crate::pensieve::store::Error::Changed(m, _) => {
            db::DbError::msg(m)
        }
    })?;
    if marked > 0 {
        tracing::info!("pensieve 전체 안의 규칙 표시: {marked}");
    }
    if CONFIG.pensieve_seed {
        use crate::pensieve::store::Error as PvError;
        let seeded = crate::pensieve::store::seed_all(&db::conn(), crate::pensieve::today())
            .map_err(|e| match e {
                PvError::Db(e) => e,
                PvError::Bad(m) | PvError::Changed(m, _) => db::DbError::msg(m),
            })?;
        if seeded["created"] != 0 || seeded["retired"] != 0 {
            tracing::info!("pensieve 전체 계층: {seeded}");
        }
    }
    crate::pensieve::embed::start();
    session::init_store()?;
    crate::users::guard_sessions(&db::conn())?;
    files::measure_all()?;
    store::open().map_err(|e| db::DbError::msg(e.to_string()))?;
    pending::start()?;
    notices::start()?;
    backup::start();
    files::start();
    Ok(App {
        routes: routes::build(),
        session: session::Config {
            secret: CONFIG.session_secret.clone(),
            secure: config::production(),
        },
    })
}

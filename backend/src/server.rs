//! HTTP 요청과 소켓을 함께 받는다. 서버와 통합 시험이 같은 함수를 쓴다
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::core::app::{App, handle};
use crate::socket;

/// 끝낼 때 열린 소켓을 기다리는 시간
const CLOSING: Duration = Duration::from_secs(3);

/// `stop` 이 true 가 되면 열린 소켓을 닫는다
pub fn router(app: Arc<App>, stop: watch::Receiver<bool>) -> Router {
    let sockets = socket::route(app.clone(), stop);
    Router::new()
        .route("/api/socket", sockets)
        .fallback(move |req: Request<Body>| handle(app.clone(), req))
}

pub async fn serve(app: App, host: &str, port: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind((host, port)).await?;
    tracing::info!("Server listening at http://{host}:{port}");
    serve_on(listener, app, shutdown_signal()).await
}

/// `stop` 이 끝날 때까지. 그 뒤에는 새로 받지 않고 열린 소켓을 닫는다
pub async fn serve_on(
    listener: TcpListener,
    app: App,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let (tx, rx) = watch::channel(false);
    let tx = Arc::new(tx);
    let closing = tx.clone();
    axum::serve(listener, router(Arc::new(app), rx))
        .with_graceful_shutdown(async move {
            stop.await;
            let _ = closing.send(true);
        })
        .await?;
    // 소켓은 HTTP 연결에서 떨어져 나와 위에서 기다리지 않는다
    let _ = timeout(CLOSING, tx.closed()).await;
    Ok(())
}

async fn shutdown_signal() {
    let term = async {
        match signal(SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term => {}
    }
}

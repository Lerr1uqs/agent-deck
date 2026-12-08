use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, Uri, header},
    response::Response,
};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo},
};

pub const PORT: u16 = 8789;
const UPSTREAM: &str = "127.0.0.1:8082";
const LOCAL_HOST: &str = "127.0.0.1:8789";
const LOCAL_ORIGIN: &str = "http://127.0.0.1:8789";

#[derive(Clone)]
struct Proxy {
    client: Client<HttpConnector, Body>,
    deck_origin: String,
}

/// 将终端放在单独的回环来源，避免看板脚本和终端文档共享来源。
pub fn router(deck_port: u16) -> Router {
    let proxy = Proxy {
        client: Client::builder(TokioExecutor::new()).build_http(),
        deck_origin: format!("http://127.0.0.1:{deck_port}"),
    };
    Router::new().fallback(forward).with_state(proxy)
}

/// 保留原版 Zellij 客户端的路径、登录 cookie 和两个 WebSocket 连接。
async fn forward(State(proxy): State<Proxy>, mut request: Request) -> Result<Response, StatusCode> {
    let headers = request.headers_mut();
    if headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        != Some(LOCAL_HOST)
    {
        return Err(StatusCode::FORBIDDEN);
    }

    // 终端页发出的同源请求转发给 Zellij，拒绝其他网页对终端发起跨来源请求。
    if let Some(origin) = headers.get(header::ORIGIN) {
        if origin != LOCAL_ORIGIN {
            return Err(StatusCode::FORBIDDEN);
        }
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:8082"),
        );
    }
    headers.insert(header::HOST, HeaderValue::from_static(UPSTREAM));
    headers.remove("proxy-connection");

    let browser_upgrade = request
        .headers()
        .contains_key(header::UPGRADE)
        .then(|| hyper::upgrade::on(&mut request));
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |path| path.as_str());
    *request.uri_mut() =
        Uri::try_from(format!("http://{UPSTREAM}{path}")).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut response = proxy
        .client
        .request(request)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    if let Some(browser) = browser_upgrade
        && response.status() == StatusCode::SWITCHING_PROTOCOLS
    {
        let upstream = hyper::upgrade::on(&mut response);
        // HTTP 握手完成后透明复制双向字节，终端协议仍由 Zellij 管理。
        tokio::spawn(async move {
            if let (Ok(browser), Ok(upstream)) = tokio::join!(browser, upstream) {
                let _ = tokio::io::copy_bidirectional(
                    &mut TokioIo::new(browser),
                    &mut TokioIo::new(upstream),
                )
                .await;
            }
        });
    }

    // 只在这个代理来源允许 Deck 嵌入，并保留上游已有的其余 CSP 指令。
    let headers = response.headers_mut();
    headers.remove(header::X_FRAME_OPTIONS);
    let existing = headers
        .get(header::CONTENT_SECURITY_POLICY)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let policy = format!("{existing}; frame-ancestors {}", proxy.deck_origin);
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&policy).map_err(|_| StatusCode::BAD_GATEWAY)?,
    );
    Ok(response.map(Body::new))
}

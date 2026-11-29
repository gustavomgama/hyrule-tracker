use std::convert::Infallible;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{to_bytes, Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::Response;
use axum::Router;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio::sync::oneshot;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::bridge::{Backend, Failure};

pub const DEFAULT_PORT: u16 = 5184;
pub const MAX_BODY: usize = 256 * 1024;
pub const RETRY_MS: u64 = 2_000;
pub const PING_SECS: u64 = 25;
pub const JSON_TYPE: &str = "application/json";
pub const TEXT_TYPE: &str = "text/plain; charset=utf-8";
pub const EVENT_TYPE: &str = "text/event-stream";

type Client = UnboundedSender<Result<Bytes, Infallible>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpcError {
    Unknown,
    Failed,
}

pub type Rpc = Arc<dyn Fn(&str, &[Value]) -> Result<Value, RpcError> + Send + Sync>;
pub type RequestLog = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Options {
    pub root: PathBuf,
    pub port: u16,
    pub host: Option<IpAddr>,
    pub base_path: Option<String>,
    pub rpc: Rpc,
    pub on_request: Option<RequestLog>,
}

impl Options {
    pub fn new(root: impl Into<PathBuf>, rpc: Rpc) -> Self {
        Self {
            root: root.into(),
            port: DEFAULT_PORT,
            host: None,
            base_path: None,
            rpc,
            on_request: None,
        }
    }
}

pub struct Server {
    port: u16,
    clients: Arc<Mutex<Vec<Client>>>,
    stop: Option<oneshot::Sender<()>>,
    runtime: Option<tokio::runtime::Runtime>,
}

impl Server {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn broadcast(&self, event: &str, data: &Value) {
        push(
            &self.clients,
            Bytes::from(format!("event: {event}\ndata: {data}\n\n")),
        );
    }

    pub fn clients(&self) -> usize {
        lock(&self.clients).len()
    }

    pub fn close(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        lock(&self.clients).clear();
        self.runtime.take();
    }
}

struct App {
    root: PathBuf,
    base_path: Option<String>,
    rpc: Rpc,
    on_request: Option<RequestLog>,
    clients: Arc<Mutex<Vec<Client>>>,
}

struct Ctx {
    method: Method,
    logged: String,
    host: Option<String>,
}

pub fn start(options: Options) -> io::Result<Server> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let root = std::path::absolute(&options.root).unwrap_or(options.root);
    let clients = Arc::new(Mutex::new(Vec::new()));
    let app = Arc::new(App {
        root,
        base_path: options.base_path,
        rpc: options.rpc,
        on_request: options.on_request,
        clients: Arc::clone(&clients),
    });
    let address = SocketAddr::new(
        options.host.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        options.port,
    );
    let listener = runtime.block_on(TcpListener::bind(address))?;
    let port = listener.local_addr()?.port();
    let (stop, stopped) = oneshot::channel();
    let router = Router::new().fallback(handle).with_state(Arc::clone(&app));
    runtime.spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = stopped.await;
            })
            .await;
    });
    let pings = Arc::clone(&clients);
    runtime.spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(PING_SECS));
        every.tick().await;
        loop {
            every.tick().await;
            push(&pings, Bytes::from_static(b": ping\n\n"));
        }
    });
    Ok(Server {
        port,
        clients,
        stop: Some(stop),
        runtime: Some(runtime),
    })
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn push(clients: &Mutex<Vec<Client>>, frame: Bytes) {
    lock(clients).retain(|client| client.send(Ok(frame.clone())).is_ok());
}

fn reply(
    status: StatusCode,
    body: Body,
    content_type: &'static str,
    cache: Option<&'static str>,
) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    if let Some(cache) = cache {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    response
}

impl App {
    fn answer(
        &self,
        ctx: &Ctx,
        status: StatusCode,
        body: &str,
        content_type: &'static str,
        cache: Option<&'static str>,
    ) -> Response {
        self.log(ctx, status);
        reply(status, Body::from(body.to_string()), content_type, cache)
    }

    fn log(&self, ctx: &Ctx, status: StatusCode) {
        let Some(log) = self.on_request.as_ref() else {
            return;
        };
        let suffix = if status == StatusCode::MISDIRECTED_REQUEST {
            format!(" (host {})", ctx.host.as_deref().unwrap_or_default())
        } else {
            String::new()
        };
        log(&format!(
            "{} {} {}{suffix}",
            ctx.method,
            ctx.logged,
            status.as_u16()
        ));
    }

    async fn rpc(&self, request: Request, ctx: &Ctx) -> Response {
        let content_type = header_text(request.headers().get(header::CONTENT_TYPE));
        if !content_type.is_some_and(|value| is_json_type(&value)) {
            return self.answer(
                ctx,
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "JSON only",
                TEXT_TYPE,
                None,
            );
        }
        let origin = header_text(request.headers().get(header::ORIGIN));
        if let Some(origin) = origin {
            let ok = origin_authority(&origin).is_some_and(|host| {
                ctx.host
                    .as_deref()
                    .is_some_and(|own| own.eq_ignore_ascii_case(host))
            });
            if !ok {
                return self.answer(ctx, StatusCode::FORBIDDEN, "Forbidden", TEXT_TYPE, None);
            }
        }
        let body = match to_bytes(request.into_body(), MAX_BODY).await {
            Ok(body) => body,
            Err(_) => {
                return self.answer(ctx, StatusCode::BAD_REQUEST, "Bad request", TEXT_TYPE, None)
            }
        };
        let Ok(call) = serde_json::from_slice::<Value>(&body) else {
            return self.answer(ctx, StatusCode::BAD_REQUEST, "Bad request", TEXT_TYPE, None);
        };
        let method = call
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let empty = Vec::new();
        let args = call.get("args").and_then(Value::as_array).unwrap_or(&empty);
        match (self.rpc)(method, args) {
            Ok(value) => {
                let body = serde_json::json!({ "result": value });
                self.answer(
                    ctx,
                    StatusCode::OK,
                    &body.to_string(),
                    JSON_TYPE,
                    Some("no-store"),
                )
            }
            Err(RpcError::Unknown) => self.answer(
                ctx,
                StatusCode::NOT_FOUND,
                "Unknown method",
                TEXT_TYPE,
                None,
            ),
            Err(RpcError::Failed) => self.answer(
                ctx,
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed",
                TEXT_TYPE,
                None,
            ),
        }
    }

    fn events(&self, ctx: &Ctx) -> Response {
        let (client, frames) = mpsc::unbounded_channel();
        let _ = client.send(Ok(Bytes::from(format!("retry: {RETRY_MS}\n\n"))));
        lock(&self.clients).push(client);
        self.log(ctx, StatusCode::OK);
        let mut response = reply(
            StatusCode::OK,
            Body::from_stream(UnboundedReceiverStream::new(frames)),
            EVENT_TYPE,
            Some("no-store"),
        );
        response
            .headers_mut()
            .insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
        response
    }

    fn file(&self, ctx: &Ctx, pathname: &str) -> Response {
        if ctx.method != Method::GET && ctx.method != Method::HEAD {
            return self.answer(
                ctx,
                StatusCode::METHOD_NOT_ALLOWED,
                "Method not allowed",
                TEXT_TYPE,
                None,
            );
        }
        let Some(decoded) = percent_decode(pathname) else {
            return self.answer(ctx, StatusCode::BAD_REQUEST, "Bad request", TEXT_TYPE, None);
        };
        let relative = if decoded.ends_with('/') {
            format!("{decoded}index.html")
        } else {
            decoded
        };
        let Some(full) = resolve(&self.root, &relative) else {
            return self.answer(ctx, StatusCode::FORBIDDEN, "Forbidden", TEXT_TYPE, None);
        };
        let Ok(data) = std::fs::read(&full) else {
            return self.answer(ctx, StatusCode::NOT_FOUND, "Not found", TEXT_TYPE, None);
        };
        let extension = full
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| format!(".{}", value.to_ascii_lowercase()))
            .unwrap_or_default();
        let cache = if extension == ".html" {
            "no-cache"
        } else {
            "max-age=3600"
        };
        let body = if ctx.method == Method::HEAD {
            Body::empty()
        } else {
            Body::from(data)
        };
        self.log(ctx, StatusCode::OK);
        reply(StatusCode::OK, body, mime(&extension), Some(cache))
    }
}

async fn handle(State(app): State<Arc<App>>, request: Request) -> Response {
    let ctx = Ctx {
        method: request.method().clone(),
        logged: "?".to_string(),
        host: header_text(request.headers().get(header::HOST)),
    };
    if !allowed_host(ctx.host.as_deref()) {
        return app.answer(
            &ctx,
            StatusCode::MISDIRECTED_REQUEST,
            "Misdirected request",
            TEXT_TYPE,
            None,
        );
    }
    let raw = request.uri().path().to_string();
    let pathname = match app.base_path.as_deref() {
        Some(base) => match raw.strip_prefix(base) {
            Some(rest) => format!("/{rest}"),
            None => return app.answer(&ctx, StatusCode::NOT_FOUND, "Not found", TEXT_TYPE, None),
        },
        None => raw,
    };
    let ctx = Ctx {
        logged: pathname.clone(),
        ..ctx
    };
    if pathname == "/api/rpc" {
        if ctx.method != Method::POST {
            return app.answer(
                &ctx,
                StatusCode::METHOD_NOT_ALLOWED,
                "Method not allowed",
                TEXT_TYPE,
                None,
            );
        }
        return app.rpc(request, &ctx).await;
    }
    if pathname == "/api/events" {
        if ctx.method != Method::GET {
            return app.answer(
                &ctx,
                StatusCode::METHOD_NOT_ALLOWED,
                "Method not allowed",
                TEXT_TYPE,
                None,
            );
        }
        return app.events(&ctx);
    }
    app.file(&ctx, &pathname)
}

pub fn tracker_rpc(backend: Arc<Mutex<Backend>>) -> Rpc {
    rpc(backend, false)
}

pub fn decky_rpc(backend: Arc<Mutex<Backend>>) -> Rpc {
    rpc(backend, true)
}

pub fn decky_token() -> Result<String, String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|error| format!("no random source: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn rpc(backend: Arc<Mutex<Backend>>, decky: bool) -> Rpc {
    Arc::new(move |method, args| {
        let Some(channel) = channel(decky, method) else {
            return Err(RpcError::Unknown);
        };
        let mut backend = lock(&backend);
        match backend.call(channel, args) {
            Ok(value) => Ok(value),
            Err(Failure::BadRequest(_)) => Ok(Value::Null),
            Err(_) => Err(RpcError::Failed),
        }
    })
}

fn channel(decky: bool, method: &str) -> Option<&'static str> {
    Some(match method {
        "getState" => "state:get",
        "getPrefs" => "prefs:get",
        "pinSlot" => "slot:pin",
        "selectProfile" => "profile:select",
        "toggleManual" => "manual:toggle",
        "setEasterEggFound" => "easter-eggs:set",
        "answerIdentify" => "identify:answer",
        "skipIdentify" => "identify:skip",
        "forgetIdentification" => "identify:forget",
        "refreshProgress" => "progress:refresh",
        "scanFolders" => "folder:scan",
        "findSaveFolders" if decky => "folder:find",
        "selectSaveFolder" if decky => "folder:select",
        "pickSaveFolder" if decky => "folder:pick",
        "setPrefs" if decky => "prefs:set",
        "setLanguage" if decky => "locale:set",
        _ => return None,
    })
}

pub fn allowed_host(host: Option<&str>) -> bool {
    let Some(name) = host.and_then(hostname) else {
        return false;
    };
    if name.starts_with('[') && name.ends_with(']') {
        return true;
    }
    if is_ipv4(&name) {
        return true;
    }
    if name == "localhost" || !name.contains('.') {
        return true;
    }
    [".local", ".lan", ".home", ".internal", ".home.arpa"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

fn hostname(authority: &str) -> Option<String> {
    let authority = authority.trim();
    if authority.is_empty() || authority.contains(['/', '?', '#', ' ', '@', '\\']) {
        return None;
    }
    let name = if authority.starts_with('[') {
        let end = authority.find(']')?;
        &authority[..=end]
    } else {
        match authority.rsplit_once(':') {
            Some((head, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
                head
            }
            _ => authority,
        }
    };
    if name.is_empty() {
        return None;
    }
    Some(name.to_ascii_lowercase())
}

fn is_ipv4(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit())
        })
}

fn origin_authority(origin: &str) -> Option<&str> {
    let (_, rest) = origin.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    (!authority.is_empty()).then_some(authority)
}

fn header_text(value: Option<&HeaderValue>) -> Option<String> {
    value
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

fn is_json_type(value: &str) -> bool {
    let value = value.trim_start();
    let Some(rest) = value
        .get(..JSON_TYPE.len())
        .filter(|head| head.eq_ignore_ascii_case(JSON_TYPE))
        .map(|_| &value[JSON_TYPE.len()..])
    else {
        return false;
    };
    rest.chars()
        .next()
        .is_none_or(|next| !next.is_alphanumeric() && next != '_')
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let pair = bytes.get(index + 1..index + 3)?;
            if !pair.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            let value = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
            out.push(value);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn resolve(root: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if !path.pop() {
                    return None;
                }
                if !path.starts_with(root) {
                    return None;
                }
            }
            other => path.push(other),
        }
    }
    Some(path)
}

fn mime(extension: &str) -> &'static str {
    match extension {
        ".html" => "text/html; charset=utf-8",
        ".js" => "text/javascript; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".json" | ".map" => "application/json",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".webp" => "image/webp",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".ico" => "image/x-icon",
        ".woff2" => "font/woff2",
        ".woff" => "font/woff",
        ".txt" => TEXT_TYPE,
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::{allowed_host, channel, decky_token, percent_decode, resolve};

    #[test]
    fn a_private_address_is_an_allowed_host() {
        for host in [
            "192.168.0.5:5184",
            "10.0.0.2",
            "127.0.0.1:5184",
            "localhost:5184",
            "deck:5184",
            "steamdeck.local",
            "tracker.home.arpa",
            "[::1]:5184",
        ] {
            assert!(allowed_host(Some(host)), "{host} should be allowed");
        }
    }

    #[test]
    fn a_public_name_is_misdirected() {
        for host in [
            "",
            "example.com",
            "tracker.example.com:5184",
            "evil.local.example.com",
            "a b",
        ] {
            assert!(!allowed_host(Some(host)), "{host} should be refused");
        }
        assert!(!allowed_host(None));
    }

    #[test]
    fn a_traversal_out_of_the_root_is_refused() {
        let root = std::env::temp_dir().join("ht-serve-root");
        assert_eq!(resolve(&root, "/index.html"), Some(root.join("index.html")));
        assert!(resolve(&root, "/../secret").is_none());
        assert!(resolve(&root, "/a/../../secret").is_none());
    }

    #[test]
    fn a_bad_percent_escape_is_refused() {
        assert_eq!(percent_decode("/a%20b").as_deref(), Some("/a b"));
        assert_eq!(percent_decode("/%zz"), None);
        assert_eq!(percent_decode("/%2"), None);
    }

    #[test]
    fn the_decky_methods_are_extra_and_the_shared_ones_stay() {
        for method in [
            "getState",
            "getPrefs",
            "pinSlot",
            "selectProfile",
            "toggleManual",
            "setEasterEggFound",
            "answerIdentify",
            "skipIdentify",
            "forgetIdentification",
            "refreshProgress",
            "scanFolders",
        ] {
            assert!(channel(false, method).is_some(), "{method} should map");
            assert!(channel(true, method).is_some(), "{method} should map");
        }
        for (method, target) in [
            ("findSaveFolders", "folder:find"),
            ("selectSaveFolder", "folder:select"),
            ("pickSaveFolder", "folder:pick"),
            ("setPrefs", "prefs:set"),
            ("setLanguage", "locale:set"),
        ] {
            assert_eq!(channel(false, method), None, "{method} is decky only");
            assert_eq!(channel(true, method), Some(target));
        }
        assert_eq!(channel(true, "dropTables"), None);
    }

    #[test]
    fn a_decky_token_is_forty_eight_lowercase_hex_digits_and_fresh() {
        let first = decky_token().expect("token");
        let second = decky_token().expect("token");
        assert_eq!(first.len(), 48);
        assert!(first
            .chars()
            .all(|value| matches!(value, '0'..='9' | 'a'..='f')));
        assert_ne!(first, second);
    }
}

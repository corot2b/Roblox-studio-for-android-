#![forbid(unsafe_code)]
pub mod jobs;
pub mod storage;
pub mod tools;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use storage::Store;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Principal {
    pub name: String,
    pub token_sha256: String,
    pub projects: Vec<String>,
    pub permissions: Vec<String>,
}
impl Principal {
    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub bind: String,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub origins: Vec<String>,
    pub principals: Vec<Principal>,
}
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.principals.is_empty() {
            return Err("configure at least one principal".into());
        }
        let mut names = std::collections::BTreeSet::new();
        let mut hashes = std::collections::BTreeSet::new();
        for p in &self.principals {
            if p.name.is_empty()
                || !names.insert(&p.name)
                || !hashes.insert(&p.token_sha256)
                || p.token_sha256.len() != 64
                || !p
                    .token_sha256
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            {
                return Err(
                    "unique principal names and lowercase SHA-256 token hashes required".into(),
                );
            }
            if p.permissions
                .iter()
                .any(|s| !["read", "edit", "render", "approve"].contains(&s.as_str()))
            {
                return Err("unknown permission".into());
            }
            for id in &p.projects {
                storage::safe_id(id)?;
            }
        }
        Ok(())
    }
}
#[derive(Clone, Serialize)]
pub struct Approval {
    pub id: String,
    pub project: String,
    pub object: u32,
    pub revision: u64,
    pub approved: bool,
}
pub struct AppState {
    _instance_lock: std::fs::File,
    pub config: Config,
    pub store: Store,
    pub queue: Arc<jobs::Queue>,
    pub mutation: Mutex<()>,
    pub approvals: Mutex<BTreeMap<String, Approval>>,
    rates: Mutex<BTreeMap<String, (Instant, u32)>>,
    requests: Arc<Semaphore>,
}
impl AppState {
    pub fn open(config: Config) -> Result<Arc<Self>, String> {
        config.validate()?;
        std::fs::create_dir_all(&config.data_dir).map_err(|e| e.to_string())?;
        let instance_lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(config.data_dir.join("server.lock"))
            .map_err(|e| e.to_string())?;
        fs2::FileExt::try_lock_exclusive(&instance_lock)
            .map_err(|_| "another Studio server is already using this data directory")?;
        let queue = Arc::new(jobs::Queue::open(config.data_dir.join("jobs"))?);
        let store = Store {
            root: config.data_dir.clone(),
        };
        for p in &config.principals {
            for id in &p.projects {
                if !store.project_path(id)?.exists() {
                    store.save(id, &studio_core::Project::default())?;
                }
            }
        }
        Ok(Arc::new(Self {
            _instance_lock: instance_lock,
            config,
            store,
            queue,
            mutation: Mutex::new(()),
            approvals: Mutex::new(BTreeMap::new()),
            rates: Mutex::new(BTreeMap::new()),
            requests: Arc::new(Semaphore::new(16)),
        }))
    }
    fn authenticate(&self, headers: &HeaderMap) -> Result<Principal, StatusCode> {
        if let Some(origin) = headers.get(header::ORIGIN) {
            let origin = origin.to_str().map_err(|_| StatusCode::FORBIDDEN)?;
            if !self.config.origins.iter().any(|allowed| allowed == origin) {
                return Err(StatusCode::FORBIDDEN);
            }
        }
        let token = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        if token.len() < 32 || token.len() > 256 {
            return Err(StatusCode::UNAUTHORIZED);
        }
        let hash = format!("{:x}", Sha256::digest(token.as_bytes()));
        let principal = self
            .config
            .principals
            .iter()
            .find(|p| bool::from(p.token_sha256.as_bytes().ct_eq(hash.as_bytes())))
            .cloned()
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let mut rates = self
            .rates
            .lock()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let entry = rates
            .entry(principal.name.clone())
            .or_insert((Instant::now(), 0));
        if entry.0.elapsed() > Duration::from_secs(60) {
            *entry = (Instant::now(), 0);
        }
        entry.1 += 1;
        if entry.1 > 180 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        Ok(principal)
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/health",
            get(|| async { Json(json!({"status":"ok","version":env!("CARGO_PKG_VERSION")})) }),
        )
        .route("/mcp", post(mcp))
        .route("/api/approvals/{id}", post(approve))
        .route("/api/projects/{project}/jobs/{id}/video", get(video))
        .route(
            "/api/projects/{project}/jobs/{id}/frames/{frame}",
            get(frame_image),
        )
        .fallback_service(tower_http::services::ServeDir::new(&state.config.web_dir))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .with_state(state)
}

fn rpc_error(id: Value, code: i64, message: &str) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})).into_response()
}

async fn mcp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Response {
    let principal = match state.authenticate(&headers) {
        Ok(p) => p,
        Err(status) => return status.into_response(),
    };
    let permit = match state.requests.clone().try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return rpc_error(id, -32600, "Expected JSON-RPC 2.0 request");
    }
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return rpc_error(id, -32600, "Missing method");
    };
    if request.get("id").is_none() {
        return if method.starts_with("notifications/") {
            StatusCode::ACCEPTED.into_response()
        } else {
            rpc_error(Value::Null, -32600, "Request ID required")
        };
    }
    match method {
        "initialize"=>Json(json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":"2025-03-26","capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"rust-production-studio","version":"0.1.0"},"instructions":"Use inspect_scene first. Edits require the current expected_revision. Only advertised tools are implemented. Destructive agent edits require a separate human-owner approval token."}})).into_response(),
        "ping"=>Json(json!({"jsonrpc":"2.0","id":id,"result":{}})).into_response(),
        "tools/list"=>Json(json!({"jsonrpc":"2.0","id":id,"result":{"tools":tools::definitions(&principal)}})).into_response(),
        "tools/call"=>{
            if headers.get("MCP-Protocol-Version").is_some_and(|v|v!="2025-03-26"){return StatusCode::BAD_REQUEST.into_response();}
            let params=request.get("params").cloned().unwrap_or(Value::Null);
            let result=tokio::task::spawn_blocking(move||{let _permit=permit;tools::execute(&state,&principal,&params)}).await;
            match result {
                Ok(Ok(value))=>Json(json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":value.to_string()}],"isError":false}})).into_response(),
                Ok(Err(message))=>Json(json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":message}],"isError":true}})).into_response(),
                Err(_)=>rpc_error(id,-32603,"Tool worker failed"),
            }
        },
        _=>rpc_error(id,-32601,"Method not supported"),
    }
}

async fn approve(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let principal = match state.authenticate(&headers) {
        Ok(p) => p,
        Err(s) => return s.into_response(),
    };
    if !principal.allows("approve") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut approvals = match state.approvals.lock() {
        Ok(a) => a,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    match approvals.get_mut(&id) {
        Some(a) if principal.projects.contains(&a.project) => {
            a.approved = true;
            Json(json!({"approval":a})).into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((project, id)): Path<(String, String)>,
) -> Response {
    let principal = match state.authenticate(&headers) {
        Ok(p) => p,
        Err(s) => return s.into_response(),
    };
    if !principal.allows("read") || !principal.projects.contains(&project) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if storage::safe_id(&id).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match state.queue.get(&id, &project) {
        Ok(j) if j.video => {}
        _ => return StatusCode::NOT_FOUND.into_response(),
    }
    match tokio::fs::File::open(state.queue.root.join(id).join("output.mp4")).await {
        Ok(file) => (
            [
                (header::CONTENT_TYPE, "video/mp4"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=studio-render.mp4",
                ),
            ],
            Body::from_stream(tokio_util::io::ReaderStream::new(file)),
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn frame_image(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((project, id, frame)): Path<(String, String, u32)>,
) -> Response {
    let principal = match state.authenticate(&headers) {
        Ok(p) => p,
        Err(s) => return s.into_response(),
    };
    if !principal.allows("read") || !principal.projects.contains(&project) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if storage::safe_id(&id).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let job = match state.queue.get(&id, &project) {
        Ok(j) => j,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    if frame < job.settings.start_frame || frame > job.settings.end_frame {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::File::open(
        state
            .queue
            .root
            .join(id)
            .join(format!("frame-{frame:06}.png")),
    )
    .await
    {
        Ok(file) => (
            [(header::CONTENT_TYPE, "image/png")],
            Body::from_stream(tokio_util::io::ReaderStream::new(file)),
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    fn setup() -> (tempfile::TempDir, Arc<AppState>, String) {
        let tmp = tempfile::tempdir().unwrap();
        let token = "a".repeat(40);
        let config = Config {
            bind: "127.0.0.1:0".into(),
            data_dir: tmp.path().into(),
            web_dir: tmp.path().join("web"),
            origins: vec![],
            principals: vec![Principal {
                name: "test".into(),
                token_sha256: format!("{:x}", Sha256::digest(token.as_bytes())),
                projects: vec!["main".into()],
                permissions: vec!["read".into(), "edit".into(), "render".into()],
            }],
        };
        (tmp, AppState::open(config).unwrap(), token)
    }
    async fn call(state: Arc<AppState>, token: &str, body: Value) -> (StatusCode, Value) {
        let response = router(state)
            .oneshot(
                Request::post("/mcp")
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
    #[tokio::test]
    async fn mcp_auth_edit_revision_and_permissions() {
        let (_tmp, state, token) = setup();
        let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"create_object","arguments":{"project_id":"main","expected_revision":0,"name":"Actual cube","geometry":{"kind":"cube"}}}});
        assert_eq!(
            call(state.clone(), "bad", request.clone()).await.0,
            StatusCode::UNAUTHORIZED
        );
        let result = call(state.clone(), &token, request.clone()).await.1;
        assert_eq!(result["result"]["isError"], false);
        assert_eq!(state.store.load("main").unwrap().objects.len(), 1);
        assert_eq!(
            call(state.clone(), &token, request).await.1["result"]["isError"],
            true
        );
        let request = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect_scene","arguments":{"project_id":"other"}}});
        assert_eq!(
            call(state, &token, request).await.1["result"]["isError"],
            true
        );
    }
    #[tokio::test]
    async fn destructive_action_requires_owner() {
        let (_tmp, state, token) = setup();
        let mut p = state.store.load("main").unwrap();
        p.create("Box", studio_core::Geometry::Cube).unwrap();
        state.store.save("main", &p).unwrap();
        let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"delete_object","arguments":{"project_id":"main","expected_revision":0,"object_id":1}}});
        let response = call(state.clone(), &token, request).await.1;
        assert_eq!(response["result"]["isError"], true);
        assert_eq!(state.store.load("main").unwrap().objects.len(), 1);
    }
}

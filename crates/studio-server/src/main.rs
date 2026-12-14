use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto::Builder,
    service::TowerToHyperService,
};
use std::{path::PathBuf, sync::Arc, time::Duration};
use studio_server::{AppState, Config, jobs, router};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--render-frame") {
        let dir = PathBuf::from(args.get(2).ok_or("frame directory required")?);
        let frame = args.get(3).ok_or("frame number required")?.parse()?;
        jobs::frame_worker(&dir, frame)?;
        return Ok(());
    }
    let config_path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("config.local.json");
    let config: Config =
        studio_server::storage::read_json(std::path::Path::new(config_path), 65536)?;
    let bind: std::net::SocketAddr = config.bind.parse()?;
    if !bind.ip().is_loopback() {
        return Err("Bind to loopback and use the TLS reverse proxy for remote access".into());
    }
    let state = AppState::open(config)?;
    let shutdown = CancellationToken::new();
    let worker_queue = state.queue.clone();
    let worker_stop = shutdown.clone();
    // Disk checkpointing and cached PNG validation stay off the HTTP runtime threads.
    let worker = std::thread::Builder::new()
        .name("render-coordinator".into())
        .spawn(move || {
            match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime.block_on(jobs::run(worker_queue, worker_stop)),
                Err(error) => eprintln!("render runtime failed: {error}"),
            }
        })?;
    let listener = tokio::net::TcpListener::bind(bind).await?;
    eprintln!("Studio listening on {bind}. Remote deployment requires TLS proxy configuration.");
    let app = router(state);
    let connections = Arc::new(tokio::sync::Semaphore::new(64));
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            biased;
            signal=tokio::signal::ctrl_c()=>{signal?;break;},
            Some(result)=tasks.join_next(),if !tasks.is_empty()=>{if let Err(error)=result{eprintln!("connection task failed: {error}");}},
            accepted=listener.accept()=>{
                let (stream,_)=accepted?;let Ok(permit)=connections.clone().try_acquire_owned()else{continue;};let service=TowerToHyperService::new(app.clone());
                tasks.spawn(async move{let _permit=permit;let mut builder=Builder::new(TokioExecutor::new());
                    builder.http1().timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(10)).max_headers(64).max_buf_size(16384);
                    builder.http2().max_concurrent_streams(16);
                    // Absolute connection lifetime also bounds slow bodies, idle peers and stalled writes.
                    match tokio::time::timeout(Duration::from_secs(180),builder.serve_connection(TokioIo::new(stream),service)).await{
                        Ok(Ok(()))=>{},Ok(Err(_))=>{},Err(_)=>eprintln!("connection deadline exceeded"),
                    }
                });
            }
        }
    }
    shutdown.cancel();
    if tokio::time::timeout(Duration::from_secs(5), async {
        while tasks.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        tasks.abort_all();
        while tasks.join_next().await.is_some() {}
    }
    let join = tokio::task::spawn_blocking(move || worker.join());
    match tokio::time::timeout(Duration::from_secs(5), join).await {
        Ok(Ok(Ok(()))) => {}
        _ => {
            eprintln!("render shutdown did not complete cleanly; persisted frames are recoverable")
        }
    }
    Ok(())
}

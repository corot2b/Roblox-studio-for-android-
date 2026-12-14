use std::{path::PathBuf, time::Duration};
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
    let bind = config.bind.clone();
    let state = AppState::open(config)?;
    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(jobs::run(state.queue.clone(), shutdown.clone()));
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    eprintln!(
        "Studio listening on {bind}. Remote deployment requires the supplied TLS proxy configuration."
    );
    let stop = shutdown.clone();
    let server = axum::serve(listener, router(state)).with_graceful_shutdown(async move {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("signal handler: {error}");
        }
        stop.cancel();
    });
    let server_result = server.await;
    shutdown.cancel();
    match tokio::time::timeout(Duration::from_secs(5), worker).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => eprintln!("render worker failed: {e}"),
        Err(_) => eprintln!("render shutdown deadline exceeded; completed frames remain on disk"),
    }
    server_result?;
    Ok(())
}

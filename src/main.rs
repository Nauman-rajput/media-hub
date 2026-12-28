use media_hub::app::{create_router, AppOptions, AppState};
use media_hub::core::config::run_setup;
use media_hub::core::net::get_lan_addresses;
use std::net::SocketAddr;
use std::path::PathBuf;

fn detect_base_dir() -> PathBuf {
    if let Ok(env_dir) = std::env::var("MEDIA_HUB_DIR") {
        let p = PathBuf::from(env_dir);
        if p.join("public").is_dir() {
            return p;
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("public").is_dir() {
            return cwd;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("public").is_dir() {
                return dir.to_path_buf();
            }
            // Handle target/release/media-hub or target/debug/media-hub
            if let Some(p2) = dir.parent().and_then(|p| p.parent()) {
                if p2.join("public").is_dir() {
                    return p2.to_path_buf();
                }
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let base_dir = detect_base_dir();

    if args.iter().any(|a| a == "--setup") {
        let auto = args.iter().any(|a| a == "--auto" || a == "--yes" || a == "-y");
        let dry = args.iter().any(|a| a == "--check" || a == "--dry-run");
        if let Err(e) = run_setup(&base_dir, auto, dry) {
            eprintln!("[ERROR] {}", e);
            std::process::exit(1);
        }
        return;
    }

    let state = AppState::new(AppOptions {
        base_dir,
        config_override: None,
        quiet: false,
        no_save_config: false,
    });
    let cfg = state.get_config();
    let router = create_router(state.clone());

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[ERROR] Could not bind to {}: {}", addr, e);
            std::process::exit(1);
        }
    };

    let lans = get_lan_addresses();
    println!("\n  ================================================");
    println!("  MEDIA HUB (Rust | {} mode) — Live Logs Active", cfg.mode);
    println!("  ================================================");
    println!("  Local:     http://localhost:{}", cfg.port);
    for ip in lans {
        println!(
            "  LAN URL:   http://{}:{}  (LAN={})",
            ip,
            cfg.port,
            if cfg.lan_access { "ON" } else { "OFF" }
        );
    }
    println!("  Library:   {}", cfg.library_folder);
    println!("  Downloads: {}", cfg.download_folder);
    println!("  ================================================\n");

    let shutdown_state = state.clone();
    let shutdown = async move {
        let ctrl_c = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        #[cfg(unix)]
        let terminate = async {
            if let Ok(mut sig) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                sig.recv().await;
            }
        };
        #[cfg(not(unix))]
        let terminate = std::future::pending::<()>();

        tokio::select! {
            _ = ctrl_c => {},
            _ = terminate => {},
        }
        shutdown_state.close().await;
    };

    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    if let Err(e) = axum::serve(listener, service)
        .with_graceful_shutdown(shutdown)
        .await
    {
        eprintln!("[ERROR] Server error: {}", e);
        std::process::exit(1);
    }
}

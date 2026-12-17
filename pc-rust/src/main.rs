#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use minidrop::config::{default_data_dir, AppConfig, CliOptions};
use minidrop::discovery::{list_lan_ipv4s, run_discovery_service, PeerRegistry};
use minidrop::server::{build_router, AppState};
use minidrop::store::Store;
use minidrop::tray::{launch_or_focus_ui_standalone, run_tray_loop};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

async fn serve_app(state: Arc<AppState>, shutdown_notify: Option<Arc<tokio::sync::Notify>>) {
    let port = state.config.http_port;
    let discovery_cfg = state.config.clone();
    let discovery_peers = state.peers.clone();

    tokio::spawn(async move {
        run_discovery_service(discovery_cfg, discovery_peers).await;
    });

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[MiniDrop] Failed to bind HTTP port {port}: {e}");
            std::process::exit(1);
        }
    };

    let router = build_router(state);
    let make_svc = router.into_make_service_with_connect_info::<SocketAddr>();

    let server = axum::serve(listener, make_svc);
    if let Some(notify) = shutdown_notify {
        let _ = server
            .with_graceful_shutdown(async move {
                notify.notified().await;
            })
            .await;
    } else {
        let _ = server
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await;
    }
}

fn main() {
    let opts = match CliOptions::parse() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Argument error: {e}");
            std::process::exit(2);
        }
    };

    if opts.ui_mode {
        let port = opts.port.unwrap_or(7878);
        launch_or_focus_ui_standalone(port);
        return;
    }

    let data_dir = opts.data_dir.clone().unwrap_or_else(default_data_dir);
    let config = match AppConfig::load_or_create(&data_dir, &opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to initialize config in {}: {e}", data_dir.display());
            std::process::exit(1);
        }
    };

    // If a daemon is already running on this port, open or focus the native client window
    if !opts.headless {
        let probe_addr = SocketAddr::from(([127, 0, 0, 1], config.http_port));
        if TcpStream::connect_timeout(&probe_addr, Duration::from_millis(250)).is_ok() {
            launch_or_focus_ui_standalone(config.http_port);
            return;
        }
    }

    let store = match Store::load(&config.data_dir, &config.received_dir, &config.outbox_dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to initialize store: {e}");
            std::process::exit(1);
        }
    };

    let peers = PeerRegistry::new();
    let tray_received_dir = store.received_dir_handle();
    let state = Arc::new(AppState {
        config: config.clone(),
        store,
        peers,
    });

    let lan_ips = list_lan_ipv4s();
    println!("=== MiniDrop v{} ===", env!("CARGO_PKG_VERSION"));
    println!("Device Name : {}", config.device_name);
    println!("Local UI    : http://127.0.0.1:{}", config.http_port);
    for ip in &lan_ips {
        println!(
            "Phone URL   : http://{}:{}/?token={}",
            ip, config.http_port, config.pair_pin
        );
    }
    println!("Pairing PIN : {}", config.pair_pin);
    println!("Received Dir: {}", config.received_dir.display());

    if opts.headless || !cfg!(target_os = "windows") {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime");
        rt.block_on(serve_app(state, None));
    } else {
        let shutdown = Arc::new(tokio::sync::Notify::new());
        let shutdown_bg = Arc::clone(&shutdown);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("failed to build tokio runtime");
            rt.block_on(serve_app(state, Some(shutdown_bg)));
        });

        run_tray_loop(
            config.http_port,
            tray_received_dir,
            config.pair_pin.clone(),
            !opts.minimized,
        );

        shutdown.notify_waiters();
        let _ = server_thread.join();
    }
}

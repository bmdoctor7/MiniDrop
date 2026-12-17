use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_id: String,
    pub device_name: String,
    pub http_port: u16,
    pub discovery_port: u16,
    pub pair_pin: String,
    pub received_dir: PathBuf,
    pub outbox_dir: PathBuf,
    #[serde(skip)]
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct CliOptions {
    pub port: Option<u16>,
    pub discovery_port: Option<u16>,
    pub data_dir: Option<PathBuf>,
    pub received_dir: Option<PathBuf>,
    pub pin: Option<String>,
    pub headless: bool,
    pub no_browser: bool,
    pub ui_mode: bool,
    pub minimized: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            port: None,
            discovery_port: None,
            data_dir: None,
            received_dir: None,
            pin: None,
            headless: false,
            no_browser: false,
            ui_mode: false,
            minimized: false,
        }
    }
}

impl CliOptions {
    pub fn parse() -> Result<Self, String> {
        let mut opts = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--port" => {
                    let val = args.next().ok_or("--port requires a value")?;
                    opts.port = Some(val.parse::<u16>().map_err(|_| "Invalid --port value")?);
                }
                "--discovery-port" => {
                    let val = args.next().ok_or("--discovery-port requires a value")?;
                    opts.discovery_port = Some(
                        val.parse::<u16>()
                            .map_err(|_| "Invalid --discovery-port value")?,
                    );
                }
                "--data-dir" => {
                    let val = args.next().ok_or("--data-dir requires a value")?;
                    opts.data_dir = Some(PathBuf::from(val));
                }
                "--received-dir" => {
                    let val = args.next().ok_or("--received-dir requires a value")?;
                    if val.trim().is_empty() {
                        return Err("--received-dir cannot be empty".to_string());
                    }
                    opts.received_dir = Some(PathBuf::from(val));
                }
                "--pin" => {
                    let val = args.next().ok_or("--pin requires a value")?;
                    if val.trim().is_empty() {
                        return Err("--pin cannot be empty".to_string());
                    }
                    opts.pin = Some(val);
                }
                "--headless" => {
                    opts.headless = true;
                    opts.no_browser = true;
                    opts.minimized = true;
                }
                "--no-browser" | "--minimized" => {
                    opts.no_browser = true;
                    opts.minimized = true;
                }
                "--ui" => {
                    opts.ui_mode = true;
                }
                "--help" | "-h" => {
                    println!(
                        "MiniDrop v{}\n\
                         Usage: minidrop [OPTIONS]\n\
                         Options:\n\
                         \x20 --port <PORT>            HTTP server port (default: 7878)\n\
                         \x20 --discovery-port <PORT>  UDP discovery port (default: 45878)\n\
                         \x20 --data-dir <PATH>        Data directory (default: %LOCALAPPDATA%/MiniDrop)\n\
                         \x20 --received-dir <PATH>    Override received files directory\n\
                         \x20 --pin <PIN>              Override pairing PIN\n\
                         \x20 --ui                     Launch native desktop client window\n\
                         \x20 --minimized              Start in system tray without opening client window\n\
                         \x20 --headless               Run without tray icon or client window",
                        env!("CARGO_PKG_VERSION")
                    );
                    std::process::exit(0);
                }
                other => {
                    return Err(format!("Unknown argument: {other}"));
                }
            }
        }
        Ok(opts)
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        if !local_app_data.trim().is_empty() {
            return PathBuf::from(local_app_data).join("MiniDrop");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".minidrop");
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("minidrop_data")
}

fn generate_pin() -> String {
    let raw = Uuid::new_v4().as_u128();
    let num = (raw % 900_000) + 100_000;
    format!("{num:06}")
}

fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Windows-PC".to_string())
}

impl AppConfig {
    pub fn load_or_create(data_dir: &Path, opts: &CliOptions) -> std::io::Result<Self> {
        fs::create_dir_all(data_dir)?;
        let config_path = data_dir.join("config.json");

        let mut cfg = if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            serde_json::from_str::<AppConfig>(&content).unwrap_or_else(|_| Self::fresh(data_dir))
        } else {
            Self::fresh(data_dir)
        };

        cfg.data_dir = data_dir.to_path_buf();

        if let Some(port) = opts.port {
            cfg.http_port = port;
        }
        if let Some(discovery_port) = opts.discovery_port {
            cfg.discovery_port = discovery_port;
        }
        if let Some(received_dir) = &opts.received_dir {
            cfg.received_dir = received_dir.clone();
        }
        if let Some(pin) = &opts.pin {
            cfg.pair_pin = pin.clone();
        }

        fs::create_dir_all(&cfg.received_dir)?;
        fs::create_dir_all(&cfg.outbox_dir)?;
        cfg.save()?;

        Ok(cfg)
    }

    pub fn save(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        let config_path = self.data_dir.join("config.json");
        let tmp_path = self.data_dir.join("config.json.tmp");
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&tmp_path, json)?;
        replace_file(&tmp_path, &config_path)
    }

    pub fn fresh(data_dir: &Path) -> Self {
        Self {
            device_id: Uuid::new_v4().to_string(),
            device_name: default_device_name(),
            http_port: 7878,
            discovery_port: 45878,
            pair_pin: generate_pin(),
            received_dir: data_dir.join("received"),
            outbox_dir: data_dir.join("outbox"),
            data_dir: data_dir.to_path_buf(),
        }
    }
}

pub fn replace_file(tmp: &Path, dest: &Path) -> std::io::Result<()> {
    match fs::rename(tmp, dest) {
        Ok(()) => Ok(()),
        Err(err) => {
            if dest.exists() {
                let _ = fs::remove_file(dest);
                fs::rename(tmp, dest)
            } else {
                Err(err)
            }
        }
    }
}

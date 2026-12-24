//! muse-laptop-bridge
//!
//! A small Rust program that joins a tailnet as its own node (via the
//! `tailscale` crate, a.k.a. tailscale-rs) and forwards TCP connections
//! arriving on the tailnet to a local service — by default the laptop's
//! SSH server at 127.0.0.1:22.
//!
//! This lets Muse reach the laptop over SSH without installing the
//! (Go) Tailscale client on the laptop. The only networking software
//! running on the laptop for this is Rust.
//!
//! Configuration is via environment variables; see README.md.

use std::{env, error::Error, net::SocketAddr, path::PathBuf, process::ExitCode, time::Duration};

use tailscale::{Config, Device};
use tokio::{io::copy_bidirectional, net::TcpStream, signal, time::timeout};

/// How long to wait when connecting to the local target service.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

struct Settings {
    /// File holding this node's persistent identity keys.
    /// Created on first run; keep it private (it is this node's identity).
    key_file: PathBuf,
    /// Auth key for first registration. Only needed until the key file
    /// is registered; afterwards it can (and should) be unset.
    auth_key: Option<String>,
    /// Hostname this node requests on the tailnet.
    hostname: String,
    /// Optional control server URL (e.g. a self-hosted Headscale).
    /// Defaults to Tailscale's control server.
    control_url: Option<url::Url>,
    /// Port to listen on, on this node's tailnet IPv4 address.
    listen_port: u16,
    /// Local address to forward connections to.
    target: SocketAddr,
}

impl Settings {
    fn from_env() -> Result<Self, Box<dyn Error>> {
        let key_file = env::var_os("BRIDGE_KEY_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(default_key_file);

        let control_url = match env::var("TS_CONTROL_URL") {
            Ok(raw) if !raw.trim().is_empty() => Some(raw.trim().parse()?),
            _ => None,
        };

        let listen_port = match env::var("BRIDGE_LISTEN_PORT") {
            Ok(raw) => raw.trim().parse()?,
            Err(_) => 22,
        };

        let target: SocketAddr = match env::var("BRIDGE_TARGET") {
            Ok(raw) => raw.trim().parse()?,
            Err(_) => "127.0.0.1:22".parse().expect("static address parses"),
        };

        Ok(Settings {
            key_file,
            auth_key: env::var("TS_AUTH_KEY")
                .ok()
                .filter(|k| !k.trim().is_empty()),
            hostname: env::var("BRIDGE_HOSTNAME").unwrap_or_else(|_| "laptop-bridge".to_owned()),
            control_url,
            listen_port,
            target,
        })
    }
}

/// Default identity file: `$XDG_STATE_HOME/muse-laptop-bridge/tsrs_keys.json`,
/// falling back to `~/.local/state/...`, then the current directory.
fn default_key_file() -> PathBuf {
    if let Some(state) = env::var_os("XDG_STATE_HOME") {
        return PathBuf::from(state)
            .join("muse-laptop-bridge")
            .join("tsrs_keys.json");
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home).join(".local/state/muse-laptop-bridge/tsrs_keys.json");
    }
    PathBuf::from("tsrs_keys.json")
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("muse-laptop-bridge: error: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let settings = Settings::from_env()?;

    if let Some(parent) = settings.key_file.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let mut config = Config::default_with_key_file(&settings.key_file).await?;
    config.requested_hostname = Some(settings.hostname.clone());
    config.client_name = Some("muse-laptop-bridge".to_owned());
    if let Some(control_url) = settings.control_url.clone() {
        config.control_server_url = control_url;
    }

    if settings.auth_key.is_none() {
        eprintln!(
            "muse-laptop-bridge: no TS_AUTH_KEY set; assuming {} is already registered",
            settings.key_file.display()
        );
    }

    let dev = Device::new(&config, settings.auth_key.clone()).await?;

    let tailnet_ip = dev.ipv4_addr().await?;
    let listen_addr: SocketAddr = (tailnet_ip, settings.listen_port).into();
    let listener = dev.tcp_listen(listen_addr).await?;

    eprintln!(
        "muse-laptop-bridge: node '{}' is on the tailnet at {}",
        settings.hostname, tailnet_ip
    );
    eprintln!(
        "muse-laptop-bridge: forwarding tailnet {} -> local {}",
        listen_addr, settings.target
    );
    eprintln!("muse-laptop-bridge: press Ctrl-C to stop");

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let conn = accepted?;
                let target = settings.target;
                tokio::spawn(async move {
                    let remote = conn.remote_addr();
                    if let Err(err) = forward(conn, target).await {
                        eprintln!("muse-laptop-bridge: connection from {remote} failed: {err}");
                    }
                });
            }
            _ = signal::ctrl_c() => {
                eprintln!("muse-laptop-bridge: shutting down");
                return Ok(());
            }
        }
    }
}

/// Forward one tailnet connection to the local target service and back.
async fn forward(
    mut inbound: tailscale::netstack::TcpStream,
    target: SocketAddr,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let remote = inbound.remote_addr();
    let mut local = timeout(CONNECT_TIMEOUT, TcpStream::connect(target))
        .await
        .map_err(|_| format!("timed out connecting to local target {target}"))??;

    eprintln!("muse-laptop-bridge: {remote} -> {target}");
    let (from_remote, from_local) = copy_bidirectional(&mut inbound, &mut local).await?;
    eprintln!(
        "muse-laptop-bridge: {remote} closed ({from_remote} bytes in, {from_local} bytes out)"
    );
    Ok(())
}

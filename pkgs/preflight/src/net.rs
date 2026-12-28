// SPDX-License-Identifier: GPL-3.0-or-later
//! Hold the system build until the binary cache is reachable.
//!
//! Nix started without a network turns substitution off ("you don't have
//! Internet access") and plans to build the whole closure from source, down to
//! the compiler bootstrap (2026-12-28: 3,696 derivations, after Wi-Fi was off
//! as the build began). Waiting costs nothing next to that.
// Rust guideline compliant 2026-05-18

use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// The substituter the build depends on; reaching it proves DNS and routing.
pub const HOST: &str = "cache.nixos.org";

/// Time allowed for one address to accept the connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Pause between probes while offline.
const POLL: Duration = Duration::from_secs(5);

/// How long a run waits before it gives up. Bounded because the run holds off
/// suspend, so an unattended laptop must not stay awake forever.
pub const LIMIT: Duration = Duration::from_secs(30 * 60);

/// Whether the binary cache accepts a connection. Behind a proxy a direct
/// connection proves nothing, so the answer there is always yes.
pub fn online() -> bool {
    let proxied = ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()));
    proxied
        || (HOST, 443_u16).to_socket_addrs().is_ok_and(|mut addrs| {
            addrs.any(|addr| TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).is_ok())
        })
}

/// Probe until `probe` answers yes (`true`) or `limit` has passed (`false`).
pub fn wait_until(mut probe: impl FnMut() -> bool, limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        if probe() {
            return true;
        }
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return false;
        }
        std::thread::sleep(POLL.min(left));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answering_probe_ends_the_wait() {
        assert!(wait_until(|| true, Duration::ZERO));
    }

    #[test]
    fn a_silent_network_gives_up_at_the_limit() {
        let mut probes = 0;
        assert!(!wait_until(
            || {
                probes += 1;
                false
            },
            Duration::from_millis(10)
        ));
        assert_eq!(probes, 2);
    }
}

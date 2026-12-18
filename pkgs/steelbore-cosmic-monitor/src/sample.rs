// SPDX-License-Identifier: GPL-3.0-or-later
//
// Readings from /proc, split into a read (I/O) and a parse (pure, tested)
// half each, so the parsers can be checked against fixed text.

// Rust guideline compliant 2026-05-18

/// Aggregate CPU time from `/proc/stat`, in clock ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTimes {
    busy: u64,
    total: u64,
}

impl CpuTimes {
    /// Busy share since `prev`, as a whole percentage; `None` when no time
    /// passed (two reads inside one tick) or the counters went backwards.
    pub fn busy_percent_since(self, prev: Self) -> Option<u8> {
        let total = self.total.checked_sub(prev.total)?;
        let busy = self.busy.checked_sub(prev.busy)?;
        if total == 0 {
            return None;
        }
        // busy <= total, so the quotient is at most 100 and fits in u8.
        u8::try_from(busy.min(total) * 100 / total).ok()
    }
}

/// Bytes received and sent, summed over the physical links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetBytes {
    rx: u64,
    tx: u64,
}

impl NetBytes {
    /// Download and upload in bytes per second over `secs` since `prev`;
    /// `None` when no time passed or a counter went backwards (a link
    /// went away, taking its total with it).
    pub fn rate_since(self, prev: Self, secs: f64) -> Option<(f64, f64)> {
        if secs <= 0.0 {
            return None;
        }
        let rx = self.rx.checked_sub(prev.rx)?;
        let tx = self.tx.checked_sub(prev.tx)?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "byte deltas over two seconds are far below 2^52"
        )]
        Some((rx as f64 / secs, tx as f64 / secs))
    }
}

/// Parses the aggregate `cpu ` line of `/proc/stat`.
///
/// Busy is user + nice + system + irq + softirq + steal; idle and iowait
/// are the rest. `guest` and `guest_nice` are already inside user and nice.
pub fn parse_cpu(stat: &str) -> Option<CpuTimes> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let f: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [user, nice, system, idle, iowait, irq, softirq, steal] = f.as_slice().try_into().ok()?;
    let busy = user + nice + system + irq + softirq + steal;
    Some(CpuTimes {
        busy,
        total: busy + idle + iowait,
    })
}

/// Used memory as a whole percentage: (`MemTotal` - `MemAvailable`) / `MemTotal`,
/// which is what procps' `free` reports as used.
pub fn parse_ram_percent(meminfo: &str) -> Option<u8> {
    let field = |name: &str| -> Option<u64> {
        meminfo
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    let total = field("MemTotal")?;
    let available = field("MemAvailable")?;
    if total == 0 {
        return None;
    }
    u8::try_from(total.saturating_sub(available) * 100 / total).ok()
}

/// Whether an interface is a physical link (ethernet or wireless).
fn is_physical(name: &str) -> bool {
    name.starts_with("en") || name.starts_with("eth") || name.starts_with("wl")
}

/// Sums received and transmitted bytes of the physical links in
/// `/proc/net/dev` (receive bytes are the first field after the colon,
/// transmit bytes the ninth).
pub fn parse_net(dev: &str) -> NetBytes {
    let mut sum = NetBytes { rx: 0, tx: 0 };
    for line in dev.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        if !is_physical(name.trim()) {
            continue;
        }
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let (Some(rx), Some(tx)) = (fields.first(), fields.get(8)) else {
            continue;
        };
        let (Ok(rx), Ok(tx)) = (rx.parse::<u64>(), tx.parse::<u64>()) else {
            continue;
        };
        sum.rx += rx;
        sum.tx += tx;
    }
    // No physical link at all reads as zero traffic, not as an error.
    sum
}

/// A rate in the eww bars' format (lib/eww-net-rate.nix): "0B", "512K",
/// "2.3M" -- floored, one decimal only for megabytes, and no ".0".
pub fn format_rate(bytes_per_sec: f64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1_048_576.0;
    if bytes_per_sec >= MIB {
        let tenths = (bytes_per_sec / (MIB / 10.0)).floor() / 10.0;
        let text = format!("{tenths:.1}");
        format!("{}M", text.strip_suffix(".0").unwrap_or(&text))
    } else if bytes_per_sec >= KIB {
        format!("{:.0}K", (bytes_per_sec / KIB).floor())
    } else {
        format!("{:.0}B", bytes_per_sec.max(0.0).floor())
    }
}

pub fn read_cpu() -> Option<CpuTimes> {
    parse_cpu(&std::fs::read_to_string("/proc/stat").ok()?)
}

pub fn read_ram_percent() -> Option<u8> {
    parse_ram_percent(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

pub fn read_net() -> Option<NetBytes> {
    Some(parse_net(&std::fs::read_to_string("/proc/net/dev").ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_busy_share() {
        let a = parse_cpu("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 2 3 4 5 6 7 8\n").unwrap();
        let b = parse_cpu("cpu  200 0 200 1300 300 0 0 0 0 0\n").unwrap();
        // busy +200 of total +1000.
        assert_eq!(b.busy_percent_since(a), Some(20));
        assert_eq!(a.busy_percent_since(a), None);
        assert_eq!(a.busy_percent_since(b), None);
    }

    #[test]
    fn ram_matches_free() {
        let m = "MemTotal:       16000000 kB\nMemFree:  1 kB\nMemAvailable:    4000000 kB\n";
        assert_eq!(parse_ram_percent(m), Some(75));
        assert_eq!(parse_ram_percent("MemFree: 1 kB\n"), None);
    }

    #[test]
    fn net_counts_physical_links_only() {
        let dev = "Inter-|   Receive  |  Transmit\n face |bytes packets ...\n    lo: 999 1 0 0 0 0 0 0 999 1 0 0 0 0 0 0\nwlp0s20f3: 1000 5 0 0 0 0 0 0 200 3 0 0 0 0 0 0\n enp0s31f6: 24 1 0 0 0 0 0 0 6 1 0 0 0 0 0 0\n  tun0: 500 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\n";
        assert_eq!(parse_net(dev), NetBytes { rx: 1024, tx: 206 });
        let later = NetBytes { rx: 3072, tx: 206 };
        assert_eq!(
            later.rate_since(NetBytes { rx: 1024, tx: 206 }, 2.0),
            Some((1024.0, 0.0))
        );
    }

    #[test]
    fn rate_format_matches_eww() {
        assert_eq!(format_rate(0.0), "0B");
        assert_eq!(format_rate(1023.9), "1023B");
        assert_eq!(format_rate(1024.0), "1K");
        assert_eq!(format_rate(524_800.0), "512K");
        assert_eq!(format_rate(1_048_576.0), "1M");
        assert_eq!(format_rate(2_411_725.0), "2.3M");
        assert_eq!(format_rate(10_485_760.0), "10M");
    }
}

//! The network interface that carries the default route: its address, its
//! speed, and what it carried.

use std::fs;
use std::net::{IpAddr, UdpSocket};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub struct Net {
    pub interface: String,
    pub address: Option<IpAddr>,
    /// Bytes per second, down and up. `None` on the first sample.
    pub speed: Option<(f64, f64)>,
    /// Bytes since the interface came up.
    pub down_total: u64,
    pub up_total: u64,
}

/// The default route of `/proc/net/route` with the lowest metric.
// shortcut: IPv4 routes only. A machine with IPv6 alone shows no network;
// read /proc/net/ipv6_route when someone has one.
fn default_interface(routes: &str) -> Option<&str> {
    let route = |line: &'_ str| -> Option<(u32, usize, usize)> {
        let f: Vec<&str> = line.split_whitespace().collect();
        let start = line.find(f.first()?)?;
        let everywhere = *f.get(1)? == "00000000" && *f.get(7)? == "00000000";
        everywhere.then_some((f[6].parse().ok()?, start, f[0].len()))
    };
    routes
        .lines()
        .skip(1)
        .filter_map(|line| route(line).map(|(metric, start, len)| (metric, &line[start..start + len])))
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name)
}

/// The address the kernel would send from. Connecting a UDP socket only asks
/// for the route: nothing is sent, and 192.0.2.1 is a documentation address.
// shortcut: with policy routing (a VPN of wg-quick) the route may leave by
// another interface than the main table says. Use getifaddrs then.
fn address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

#[derive(Clone, PartialEq, Debug)]
struct Counters {
    interface: String,
    down: u64,
    up: u64,
}

impl Counters {
    fn since(&self, before: &Counters, elapsed: f64) -> Option<(f64, f64)> {
        if self.interface != before.interface || elapsed <= 0.0 {
            return None;
        }
        let rate = |now: u64, before: u64| Some(now.checked_sub(before)? as f64 / elapsed);
        Some((rate(self.down, before.down)?, rate(self.up, before.up)?))
    }
}

#[derive(Debug)]
pub(super) struct Source {
    root: PathBuf,
    before: Option<Counters>,
}

impl Source {
    pub fn new(root: &Path) -> Source {
        Source { root: root.to_path_buf(), before: None }
    }

    pub fn sample(&mut self, elapsed: Option<f64>) -> Option<Net> {
        let before = self.before.take();
        let routes = fs::read_to_string(self.root.join("proc/net/route")).ok()?;
        let interface = default_interface(&routes)?.to_string();
        let dir = self.root.join("sys/class/net").join(&interface).join("statistics");
        let count = |file: &str| fs::read_to_string(dir.join(file)).ok()?.trim().parse().ok();
        let now = Counters { interface, down: count("rx_bytes")?, up: count("tx_bytes")? };
        let speed = before.zip(elapsed).and_then(|(before, elapsed)| now.since(&before, elapsed));
        self.before = Some(now.clone());
        Some(Net { interface: now.interface, address: address(), speed, down_total: now.down, up_total: now.up })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n";

    #[test]
    fn the_interface_is_the_one_of_the_best_default_route() {
        let routes = format!(
            "{HEAD}wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
             eno1\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
             lan9\t0001A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0\n"
        );
        assert_eq!(default_interface(&routes), Some("eno1"));
        assert_eq!(default_interface(HEAD), None);
        assert_eq!(default_interface(""), None);
    }

    #[test]
    fn speed_needs_two_reads_of_the_same_interface() {
        let c = |name: &str, down, up| Counters { interface: name.into(), down, up };
        assert_eq!(c("a", 3000, 100).since(&c("a", 1000, 0), 2.0), Some((1000.0, 50.0)));
        assert_eq!(c("b", 3000, 100).since(&c("a", 1000, 0), 2.0), None);
        assert_eq!(c("a", 0, 0).since(&c("a", 1000, 0), 2.0), None, "the counters start again when it reconnects");
    }
}

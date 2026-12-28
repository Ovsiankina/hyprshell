//! Prints what the shell would show for internet and bluetooth, and every
//! change for some seconds. Reads only; with `--scan` it also looks for
//! networks and devices for 8 seconds, then stops looking. Run with
//! `cargo run -p hyprshell-core --example links_probe [-- --scan]`.

use hyprshell_core::bluetooth::{self, BluetoothReader};
use hyprshell_core::net::{self, NetReader};
use hyprshell_core::sysbus::{Button, Row, SystemBus};
use std::collections::BTreeSet;
use std::time::Duration;

fn print(what: &str, button: Button, rows: &[Row]) {
    println!("{what}: {} ({})", button.line, if button.on { "filled" } else { "not filled" });
    for r in rows {
        println!("    {:<28} {:<26} known={} bars={:?} {:?}", r.name, r.line, r.known, r.bars, r.join);
    }
}

fn main() {
    let mut net = NetReader::connect().expect("system bus");
    let mut blue = BluetoothReader::connect().expect("system bus");
    let net_now = net.next().expect("a first state").expect("networkmanager");
    let blue_now = blue.next().expect("a first state").expect("bluez");
    print("internet", net_now.button(), &net_now.rows());
    print("bluetooth", blue_now.button(), &blue_now.rows(&BTreeSet::new()));
    if !std::env::args().any(|a| a == "--scan") {
        return;
    }
    std::thread::spawn(move || {
        for n in net.map_while(Result::ok) {
            println!("-- internet changed: {}, {} rows", n.button().line, n.rows().len());
        }
    });
    std::thread::spawn(move || {
        for b in blue.map_while(Result::ok) {
            print("-- bluetooth changed", b.button(), &b.rows(&BTreeSet::new()));
        }
    });
    let bus = SystemBus::connect().expect("system bus");
    println!("wifi scan: {:?}", bus.run(&net_now.calls(&net::Action::Scan)));
    println!("discovery: {:?}", bus.run(&blue_now.calls(&bluetooth::Action::Discover(true))));
    println!("discovery again: {:?}", bus.run(&blue_now.calls(&bluetooth::Action::Discover(true))));
    std::thread::sleep(Duration::from_secs(8));
    println!("stop: {:?}", bus.run(&blue_now.calls(&bluetooth::Action::Discover(false))));
    std::thread::sleep(Duration::from_millis(500));
}

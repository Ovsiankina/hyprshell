//! A stand-in for polkit on a bus of its own, to try the shell's agent and
//! its card without ever asking the real one. It keeps one agent, as polkit
//! does for a session, and asks it what it reads on its standard input:
//!
//! - `begin COOKIE [MESSAGE]`: `BeginAuthentication`; the answer is printed
//!   when it comes.
//! - `as UID...`, `pid PID`, `action ID`: who may prove the next ones (root
//!   and the user who runs this until then), which process asks (this one),
//!   and what for.
//! - `cancel COOKIE`: `CancelAuthentication`.
//! - `free`: forget the agent, as a polkit that was started anew.
//!
//! It never proves anything: the stand-in for the helper has no polkit to
//! tell, so `ok` means the agent returned without an error.
//!
//! ```sh
//! dbus-daemon --session --nofork --print-address=1 &     # prints ADDRESS
//! export DBUS_SYSTEM_BUS_ADDRESS=ADDRESS HYPRSHELL_DRY_RUN=1 HYPRSHELL_FAKES=DIR
//! cp hyprshell-core/examples/polkit-agent-helper-1 DIR/  # the password is `right`
//! cargo run -p hyprshell-core --example polkit_bench     # then the shell, same variables
//! ```

use std::collections::HashMap;
use std::io::BufRead;
use std::sync::{Arc, Mutex};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Value};

const NAME: &str = "org.freedesktop.PolicyKit1";
const AGENT: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";

/// The agent's bus name and its object path.
type Agent = Arc<Mutex<Option<(String, String)>>>;

struct Authority(Agent);

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Authority {
    fn register_authentication_agent(
        &self,
        #[zbus(header)] header: Header<'_>,
        subject: (String, HashMap<String, OwnedValue>),
        locale: &str,
        object_path: &str,
    ) -> zbus::fdo::Result<()> {
        let mut agent = self.0.lock().unwrap();
        if agent.is_some() {
            return Err(zbus::fdo::Error::Failed("An authentication agent already exists for the given subject".into()));
        }
        let name = header.sender().map(|s| s.to_string()).unwrap_or_default();
        println!("registered: {name} at {object_path} for {} {:?}, locale {locale}", subject.0, subject.1);
        *agent = Some((name, object_path.into()));
        Ok(())
    }

    fn unregister_authentication_agent(&self, _subject: (String, HashMap<String, OwnedValue>), object_path: &str) {
        println!("unregistered: {object_path}");
        *self.0.lock().unwrap() = None;
    }
}

fn call(conn: &Connection, agent: &Agent, method: &str, args: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
    let Some((name, path)) = agent.lock().unwrap().clone() else { return "no agent".into() };
    match conn.call_method(Some(name.as_str()), path.as_str(), Some(AGENT), method, args) {
        Ok(_) => "ok".into(),
        Err(zbus::Error::MethodError(name, _, _)) => format!("error {name}"),
        Err(e) => format!("error {e}"),
    }
}

fn main() {
    let address = std::env::var("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_default();
    // Never on the machine's own bus, where the real polkit is.
    assert!(!address.is_empty() && !address.contains("/run/"), "set DBUS_SYSTEM_BUS_ADDRESS to a bus of your own");
    let agent = Agent::default();
    let conn = Builder::address(address.as_str())
        .and_then(|b| b.serve_at("/org/freedesktop/PolicyKit1/Authority", Authority(agent.clone())))
        .and_then(|b| b.name(NAME))
        .and_then(|b| b.build())
        .expect("the name on that bus");
    println!("polkit's stand-in is on {address}");
    let me = std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(0);
    let (mut users, mut pid, mut action) = (vec![0, me], std::process::id().to_string(), "org.example.try".to_string());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let mut words = line.splitn(3, ' ');
        let (verb, cookie, message) = (words.next().unwrap_or_default(), words.next().unwrap_or_default().to_string(), words.next());
        match verb {
            "as" => users = line.split(' ').skip(1).filter_map(|uid| uid.parse().ok()).collect(),
            "pid" => pid = cookie,
            "action" => action = cookie,
            "begin" => {
                let message = message.unwrap_or("Authentication is needed to try the card.").to_string();
                let (conn, agent, users, pid, action) = (conn.clone(), agent.clone(), users.clone(), pid.clone(), action.clone());
                // polkit waits for as long as the user takes.
                std::thread::spawn(move || {
                    let uid = |uid: &u32| ("unix-user", HashMap::from([("uid", Value::from(*uid))]));
                    let details = HashMap::from([("polkit.subject-pid", pid)]);
                    let args = (action, message, "dialog-password", details, cookie.as_str(), users.iter().map(uid).collect::<Vec<_>>());
                    println!("begin {cookie} -> {}", call(&conn, &agent, "BeginAuthentication", &args));
                });
            }
            "cancel" => println!("cancel {cookie} -> {}", call(&conn, &agent, "CancelAuthentication", &(cookie.as_str(),))),
            "free" => *agent.lock().unwrap() = None,
            _ => println!("begin COOKIE [MESSAGE] | as UID... | pid PID | action ID | cancel COOKIE | free"),
        }
    }
}

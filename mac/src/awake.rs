//! A Mac that sleeps answers nobody, and on battery it falls asleep after a minute in which nobody touches it.

use std::process::Stdio;

use tokio::process::{Child, Command};

/// Keeps this Mac from falling asleep by itself for as long as this program runs, on battery, too. Its screen may go dark all the
/// same, and closing the lid still sends it to sleep.
pub fn stay_awake() -> std::io::Result<Child> {
    let own = std::process::id().to_string();
    Command::new("/usr/bin/caffeinate").args(["-i", "-w", &own]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn()
}

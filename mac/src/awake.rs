//! A Mac that sleeps answers nobody, and on battery it falls asleep after a minute in which nobody touches it.

use std::process::Stdio;

use tokio::process::{Child, Command};

/// Keeps this Mac from falling asleep by itself for as long as this program runs, on battery, too. Its screen may go dark all the
/// same, and closing the lid still sends it to sleep.
pub fn stay_awake() -> std::io::Result<Child> {
    let own = std::process::id().to_string();
    Command::new("/usr/bin/caffeinate").args(["-i", "-w", &own]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// What macOS itself says about whoever keeps it awake.
    async fn holds(pid: u32) -> bool {
        let told = Command::new("/usr/bin/pmset").args(["-g", "assertions"]).output().await.expect("pmset runs");
        String::from_utf8_lossy(&told.stdout).lines().any(|line| line.contains(&format!("pid {pid}(")) && line.contains("PreventUserIdleSystemSleep"))
    }

    #[tokio::test]
    async fn the_mac_is_kept_awake_until_nobody_needs_it() {
        let guard = stay_awake().expect("started");
        let pid = guard.id().expect("it runs");
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert!(holds(pid).await);
        drop(guard);
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert!(!holds(pid).await);
    }
}

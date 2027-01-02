use std::time::Instant;

use clap::{Parser, Subcommand};
use freefall::core::numbers::Numbers;
use freefall::bell::Place; use freefall::companion; use freefall::agent::{Agent, Event, Outcome, Start, Task};
use freefall::brain::{Brain, Thinker};
use freefall::core::catalog::Catalog;
use freefall::consent::{self, Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode, OWN};
use freefall::core::prompt;
use freefall::jobs::Book;
use freefall::phone::Phone;
use freefall::way::Way;
use freefall::store::{self, Layouts, Passing, Plans};

/// Drives your iPhone: say what you want, it does it.
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Stays there for the Freefall app on the phone
    Serve {
        #[arg(long)]
        phone: String,
    },
    /// Starts Freefall with this Mac and lets it reach the phone without a cable
    Install {
        #[arg(long)]
        phone: String,
    },
    /// Introduces this Mac to the phone on the cable anew, when the phone does not know it any more
    Introduce {
        #[arg(long)]
        phone: String,
    },
    /// Puts an app that was built here on the phone, wherever that is. Stop the service first
    #[command(hide = true)]
    Put {
        #[arg(long)]
        phone: String,
        app: std::path::PathBuf,
    },
    /// Prints the link that tells the app where this Mac is called
    #[command(hide = true)]
    Bell {
        #[arg(long)]
        phone: String,
    },
    /// Speaks the Model Context Protocol over standard input and output, so that another program can ask the iPhone for something. That
    /// program starts it, as with: claude mcp add freefall -- /path/to/freefall mcp
    Mcp,
    /// Lets other programs of this Mac ask the iPhone for something, or stops that. Off until it is switched on here. Without on or off it
    /// says which it is
    Agents { switch: Option<Switch> },
    /// Stops starting Freefall with this Mac
    Uninstall,
    /// Stops Freefall and puts plans and habits back into plain files, for a version that knows no sealed ones. Install that
    /// one next
    Unseal,
    /// Keeps the phone's passcode in the Keychain, read from standard input, so that planned work can open the phone
    Passcode {
        #[arg(long)]
        phone: String,
        /// Remove it instead
        #[arg(long)]
        forget: bool,
    },
    /// Opens the phone with the passcode from the Keychain, in one try
    Unlock {
        #[arg(long)]
        phone: String,
    },
    /// Has the app hear a sentence, as if it had been said. Works only with a debug build of the app
    #[command(hide = true)]
    Rehearse { words: String },
    /// Does tasks, one after another
    Run {
        #[arg(long)]
        phone: String,
        /// Stay in these apps, by bundle id
        #[arg(long, value_delimiter = ',')]
        only: Option<Vec<String>>,
        /// Print every screen the model is shown
        #[arg(long)]
        trace: bool,
        #[arg(required = true)]
        tasks: Vec<String>,
    },
    /// Low-level iOS developer services over the tunnel
    #[command(subcommand)]
    Hack(HackCommand),
}

#[derive(Subcommand)]
enum HackCommand {
    /// Puts the iPhone to sleep instantly at the system level
    Sleep {
        #[arg(long)]
        phone: String,
    },
    /// Injects fake GPS coordinates into CoreLocation
    Gps {
        #[arg(long)]
        phone: String,
        lat: f64,
        long: f64,
    },
    /// Clears the fake GPS injection, returning to real hardware location
    ClearGps {
        #[arg(long)]
        phone: String,
    },
    /// Reads the battery diagnostic state (GasGauge)
    Battery {
        #[arg(long)]
        phone: String,
    },
    /// Reads the active Wi-Fi diagnostic state (SSID, BSSID, RSSI)
    Wifi {
        #[arg(long)]
        phone: String,
    },
    /// Tails a single real-time line from the iPhone's system log
    Syslog {
        #[arg(long)]
        phone: String,
    },
    /// Reads the general pasteboard, or writes text to it with --set
    Clipboard {
        #[arg(long)]
        phone: String,
        /// Text to write onto the pasteboard; omit to read what is there
        #[arg(long)]
        set: Option<String>,
    },
    /// Captures a PNG screenshot of the primary display
    Screenshot {
        #[arg(long)]
        phone: String,
        /// Write the PNG to this path instead of printing its size
        #[arg(long)]
        out: Option<String>,
    },
    /// Rotates the device 90 degrees
    Rotate {
        #[arg(long)]
        phone: String,
        /// Rotate clockwise (default is counter-clockwise)
        #[arg(long)]
        right: bool,
    },
    /// Sniffs one live network packet (interface + owning process)
    Sniff {
        #[arg(long)]
        phone: String,
    },
    /// Lists the processes running on the phone
    Ps {
        #[arg(long)]
        phone: String,
    },
    /// Kills the process with this pid
    Kill {
        #[arg(long)]
        phone: String,
        pid: u64,
    },
    /// Launches the app with this bundle id and prints its new pid
    Launch {
        #[arg(long)]
        phone: String,
        bundle_id: String,
    },
    /// Lists a directory on the phone's filesystem
    Ls {
        #[arg(long)]
        phone: String,
        path: String,
    },
    /// Reads the phone's hardware information dictionary
    Hardware {
        #[arg(long)]
        phone: String,
    },
    /// Triggers a sysdiagnose capture (dry run unless --full drains the archive)
    Sysdiagnose {
        #[arg(long)]
        phone: String,
        /// Actually collect the full archive instead of a dry run
        #[arg(long)]
        full: bool,
        /// Write the archive to this path when --full is set
        #[arg(long)]
        out: Option<String>,
    },
    /// Reads the phone's network information dictionary
    NetInfo {
        #[arg(long)]
        phone: String,
    },
    /// Resolves a pid to its executable name
    Execname {
        #[arg(long)]
        phone: String,
        pid: u32,
    },
    /// Sends one raw GDB-R command to the debugserver and prints its response
    Debug {
        #[arg(long)]
        phone: String,
        /// The GDB-R command name (e.g. qSupported, memory read)
        name: String,
        /// Hex-encoded argument parts
        #[arg(long, num_args = 0..)]
        argv: Vec<String>,
    },
    /// Lists WebKit inspector targets (apps and their inspectable pages)
    WebTargets {
        #[arg(long)]
        phone: String,
    },
    /// Evaluates JavaScript in a WebKit page and prints the CDP result
    WebEval {
        #[arg(long)]
        phone: String,
        /// The target app identifier (from web-targets)
        #[arg(long)]
        app_id: String,
        /// The page identifier (from web-targets)
        #[arg(long)]
        page_id: i64,
        /// The JavaScript expression to evaluate
        js: String,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Switch {
    On,
    Off,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (phone, limits, trace, tasks) = match Cli::parse().command {
        Command::Serve { phone } => {
            freefall::log::start();
            return Ok(freefall::serve::serve(&phone).await?);
        }
        Command::Install { phone } => return Ok(freefall::setup::install(&phone).await?),
        Command::Introduce { phone } => return Ok(freefall::setup::introduce(&phone).await?),
        Command::Put { phone, app } => {
            let Err(error) = freefall::setup::put(&phone, &app).await else { return Ok(()) };
            eprintln!("{error}");
            std::process::exit(if matches!(error, freefall::setup::SetupError::Unconfirmed { .. }) { 2 } else { 1 });
        }
        Command::Unlock { phone } => {
            let passcode = store::passcode(&phone).ok_or("no passcode in the Keychain; see `freefall passcode`")?;
            println!("{:?}", Phone::connect(&mut Way::new(&phone, store::anywhere(&phone)?)).await?.unlock(&passcode).await?);
            return Ok(());
        }
        Command::Bell { phone } => {
            let there = store::anywhere(&phone)?.ok_or("the phone was never in the private network")?;
            let place = Place::towards(there.address).await.ok_or("this Mac is not in the private network now")?;
            println!("{}", companion::bell_link(&store::shared_key()?, place.own));
            return Ok(());
        }
        Command::Rehearse { words } => return Ok(freefall::control::rehearse(&words).await?),
        Command::Mcp => {
            // what it tells a program is in the owner's language
            store::Choices::load()?;
            return Ok(freefall::mcp::run(tokio::io::BufReader::new(tokio::io::stdin()), tokio::io::stdout()).await?);
        }
        Command::Agents { switch: Some(switch) } => return Ok(store::switch_agents(matches!(switch, Switch::On))?),
        Command::Agents { switch: None } => {
            println!("{}", if store::agents_are_on()? { "on" } else { "off" });
            return Ok(());
        }
        Command::Uninstall => return Ok(freefall::setup::uninstall()?),
        Command::Unseal => return Ok(freefall::setup::go_back()?),
        Command::Passcode { phone, forget: true } => return Ok(store::forget_passcode(&phone)?),
        Command::Passcode { phone, forget: false } => {
            let mut passcode = String::new();
            std::io::stdin().read_line(&mut passcode)?;
            return Ok(store::keep_passcode(&phone, passcode.trim_end_matches(['\r', '\n']))?);
        }
        Command::Hack(sub) => {
            let phone_udid = match &sub {
                HackCommand::Sleep { phone } | HackCommand::Gps { phone, .. } | HackCommand::ClearGps { phone } | HackCommand::Battery { phone } | HackCommand::Wifi { phone } | HackCommand::Syslog { phone } | HackCommand::Clipboard { phone, .. } | HackCommand::Screenshot { phone, .. } | HackCommand::Rotate { phone, .. } | HackCommand::Sniff { phone } | HackCommand::Ps { phone } | HackCommand::Kill { phone, .. } | HackCommand::Launch { phone, .. } | HackCommand::Ls { phone, .. } | HackCommand::Hardware { phone } | HackCommand::Sysdiagnose { phone, .. } | HackCommand::NetInfo { phone } | HackCommand::Execname { phone, .. } | HackCommand::Debug { phone, .. } | HackCommand::WebTargets { phone } | HackCommand::WebEval { phone, .. } => phone,
            };
            let mut way = Way::new(phone_udid, store::anywhere(phone_udid)?);
            let route = way.open().await?;
            match sub {
                HackCommand::Sleep { .. } => {
                    route.force_sleep().await?;
                    println!("Phone is sleeping.");
                }
                HackCommand::Gps { lat, long, .. } => {
                    route.force_set_gps(lat, long).await?;
                    println!("GPS injected: lat={lat}, long={long}");
                }
                HackCommand::ClearGps { .. } => {
                    route.force_clear_gps().await?;
                    println!("GPS injection cleared.");
                }
                HackCommand::Battery { .. } => {
                    let diag = route.force_gas_gauge().await?;
                    println!("{diag:#?}");
                }
                HackCommand::Wifi { .. } => {
                    let diag = route.force_wifi_diag().await?;
                    println!("{diag:#?}");
                }
                HackCommand::Syslog { .. } => {
                    let line = route.force_syslog_line().await?;
                    println!("{line}");
                }
                HackCommand::Clipboard { set, .. } => match set {
                    Some(text) => {
                        route.force_clipboard_write(&text).await?;
                        println!("Pasteboard set.");
                    }
                    None => {
                        let text = route.force_clipboard_read().await?;
                        println!("{}", text.unwrap_or_else(|| "(empty)".into()));
                    }
                },
                HackCommand::Screenshot { out, .. } => {
                    let png = route.force_screenshot().await?;
                    match out {
                        Some(path) => {
                            std::fs::write(&path, &png)?;
                            println!("Wrote {} bytes to {path}", png.len());
                        }
                        None => println!("Screenshot: {} bytes (PNG)", png.len()),
                    }
                }
                HackCommand::Rotate { right, .. } => {
                    route.force_rotate(right).await?;
                    println!("Rotated {}", if right { "clockwise" } else { "counter-clockwise" });
                }
                HackCommand::Sniff { .. } => {
                    let packet = route.force_network_packet().await?;
                    println!("{packet}");
                }
                HackCommand::Ps { .. } => {
                    let procs = route.force_running_processes().await?;
                    for line in &procs {
                        println!("{line}");
                    }
                    println!("— {} processes", procs.len());
                }
                HackCommand::Kill { pid, .. } => {
                    route.force_kill_app(pid).await?;
                    println!("Killed pid {pid}");
                }
                HackCommand::Launch { bundle_id, .. } => {
                    let pid = route.force_launch_app(&bundle_id).await?;
                    println!("Launched {bundle_id} as pid {pid}");
                }
                HackCommand::Ls { path, .. } => {
                    let entries = route.force_directory_listing(&path).await?;
                    for entry in &entries {
                        println!("{entry}");
                    }
                }
                HackCommand::Hardware { .. } => {
                    let info = route.force_hardware_information().await?;
                    println!("{info:#?}");
                }
                HackCommand::Sysdiagnose { full, out, .. } => {
                    let out_path = out.as_deref().map(std::path::Path::new);
                    let (name, length) = route.force_sysdiagnose(!full, out_path).await?;
                    println!("sysdiagnose ({}): {name}, {length} bytes", if full { "full" } else { "dry run" });
                }
                HackCommand::NetInfo { .. } => {
                    let info = route.force_network_information().await?;
                    println!("{info:#?}");
                }
                HackCommand::Execname { pid, .. } => {
                    let name = route.force_execname_for_pid(pid).await?;
                    println!("{pid} = {name}");
                }
                HackCommand::Debug { name, argv, .. } => match route.force_debug_command(&name, &argv).await? {
                    Some(resp) => println!("{resp}"),
                    None => println!("(no response)"),
                },
                HackCommand::WebTargets { .. } => {
                    let targets = route.force_webinspect_targets().await?;
                    if targets.is_empty() {
                        println!("(no inspectable WebKit targets)");
                    }
                    for line in &targets {
                        println!("{line}");
                    }
                }
                HackCommand::WebEval { app_id, page_id, js, .. } => {
                    let result = route.force_webinspect_eval(&app_id, page_id, &js).await?;
                    println!("{result}");
                }
            }
            return Ok(());
        }
        Command::Run { phone, only, trace, tasks } => {
            // the home screen and Freefall itself are always fine
            let apps = only.map(|apps| apps.into_iter().chain(["com.apple.springboard".into(), OWN.into()]).collect());
            (phone, Limits { may_change: true, apps }, trace, tasks)
        }
    };
    let thinker = Thinker::plan("claude-sonnet-5-6");
    let mut brain = Brain::start(&thinker, &prompt::SYSTEM);
    let mut judge = Judge::new(Brain::start(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE));
    let start = Instant::now();
    let mut phone = Phone::connect(&mut Way::new(&phone, store::anywhere(&phone)?)).await?;
    let catalog = Catalog::new(phone.apps().await?);
    println!("ready in {} ms", start.elapsed().as_millis());
    let seal = store::seal()?;
    let (mut plans, mut layouts) = (Plans::load(&seal)?, Layouts::load(&seal)?);
    let mut jobs = Passing::default();
    for task in &tasks {
        println!("\n> {task}");
        let start = Instant::now();
        let notify = |event: Event| match event {
            Event::Shown { screen } if trace => println!("{}", screen.lines().map(|line| format!("  | {line}\n")).collect::<String>()),
            Event::Shown { .. } | Event::Starting { .. } | Event::Writing { .. } | Event::Heard { .. } | Event::Helpers { .. } | Event::Note { .. } | Event::Picture { .. } => {}
            Event::Look { .. } => println!("    the owner has to look at the phone"),
            Event::Thought { ms } => println!("  thought {ms:.0} ms"),
            Event::Opening { text } => println!("  said before the end: {text}"),
            Event::Step { line, ms, problem, .. } => println!("    {line}  {ms:.0} ms{}", problem.map(|why| format!("  -> {why}")).unwrap_or_default()),
        };
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        let mut told = Told::new();
        let task = Task { numbers: &mut Numbers::default(), atlas: &Atlas::default(), told: &mut told, his: Vec::new(), before: String::new(), way: String::new(), request: task, words: task, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: limits.clone(), consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut jobs, task, task, None), hands: None, web: None, vault: &[], stopped };
        let outcome = Agent::run(&mut phone, &mut brain, &catalog, task, Start::Blank, &notify).await;
        // the next task gets a fresh conversation
        brain = Brain::start(&thinker, &prompt::SYSTEM);
        let text = match outcome.map(|report| report.outcome) {
            Ok(Outcome::Done(text)) => format!("done: {text}"),
            Ok(Outcome::Answer(text)) => format!("answer: {text}"),
            Ok(Outcome::Failed(why)) => format!("failed: {why}"),
            Ok(Outcome::Stopped) => "stopped".into(),
            // only the service does jobs
            Ok(Outcome::Parts(parts)) => format!("a job of {} parts:\n{}", parts.len(), parts.iter().map(|part| format!("    {} ({})\n", part.goal, part.app)).collect::<String>()),
            Ok(Outcome::Needs(gate)) => format!("needs the owner: {}", gate.card.content),
            Err(error) => format!("error: {error}"),
        };
        println!("  {text}  [{:.1} s]", start.elapsed().as_secs_f64());
    }
    Ok(())
}

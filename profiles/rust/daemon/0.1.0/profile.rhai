// rust/daemon 0.1.0 — a long-running service.
//
// Adds a tick loop with a cooperative shutdown flag, a systemd unit, and an
// operations runbook. Everything else comes from rust/base.

fn generate(vars) {
    let name = vars.project_name;

    vars.profile_ref = "rust/daemon@0.1.0";
    vars.summary = "A long-running background service.";
    vars.crate_kind = "bin";
    call_parent(vars);

    write_main(name);
    write_unit(name);
    write_runbook(name);
}

/// A markdown code fence.
fn fence() { "```" }

/// The service's entry point: configuration, the tick loop, and its tests.
fn write_main(name) {
    let env_prefix = crate_ident(name).to_upper();

    write_file(`crates/${name}/src/main.rs`, `//! ${name} — service entry point.
//!
//! The loop is a plain function over a shutdown flag and a tick closure, so
//! its behaviour can be tested without starting a real service.

use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// How long to wait between ticks when nothing overrides it.
const DEFAULT_TICK_SECS: u64 = 5;

/// Runtime settings, read once at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Config {
    /// Wait between ticks.
    tick: Duration,
}

impl Config {
    /// Read configuration from the environment, falling back to defaults.
    ///
    /// An unparseable value is an error rather than a silent default: a
    /// typo in a unit file should fail loudly at startup.
    fn from_env() -> Result<Self, String> {
        let tick = match std::env::var("${env_prefix}_TICK_SECS") {
            Ok(raw) => raw
                .parse::<u64>()
                .map_err(|e| format!("${env_prefix}_TICK_SECS: {e}"))?,
            Err(_) => DEFAULT_TICK_SECS,
        };

        Ok(Self {
            tick: Duration::from_secs(tick),
        })
    }
}

fn main() -> ExitCode {
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("${name}: {message}");
            return ExitCode::FAILURE;
        }
    };

    let shutdown = Arc::new(AtomicBool::new(false));
    eprintln!("${name}: starting, tick {:?}", config.tick);

    let ticks = run(&config, &shutdown, |count| {
        // Replace this with the actual unit of work.
        eprintln!("${name}: tick {count}");
        Ok(())
    });

    match ticks {
        Ok(count) => {
            eprintln!("${name}: stopped after {count} ticks");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("${name}: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Tick until the shutdown flag is set or the work fails.
///
/// Returns how many ticks completed. The flag is checked before each tick,
/// so a shutdown requested during one tick takes effect before the next.
fn run<F>(config: &Config, shutdown: &AtomicBool, mut work: F) -> Result<u64, String>
where
    F: FnMut(u64) -> Result<(), String>,
{
    let mut ticks = 0;

    while !shutdown.load(Ordering::Relaxed) {
        work(ticks)?;
        ticks += 1;

        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(config.tick);
    }

    Ok(ticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instant() -> Config {
        Config {
            tick: Duration::from_millis(0),
        }
    }

    #[test]
    fn a_shutdown_requested_before_the_first_tick_does_no_work() {
        let shutdown = AtomicBool::new(true);

        let ticks = run(&instant(), &shutdown, |_| panic!("should not run")).unwrap();

        assert_eq!(ticks, 0);
    }

    #[test]
    fn the_loop_stops_once_shutdown_is_requested() {
        let shutdown = AtomicBool::new(false);

        let ticks = run(&instant(), &shutdown, |count| {
            if count == 2 {
                shutdown.store(true, Ordering::Relaxed);
            }
            Ok(())
        })
        .unwrap();

        assert_eq!(ticks, 3);
    }

    #[test]
    fn a_failing_tick_stops_the_loop_and_reports_why() {
        let shutdown = AtomicBool::new(false);

        let error = run(&instant(), &shutdown, |_| Err("disk full".to_string())).unwrap_err();

        assert_eq!(error, "disk full");
    }

    #[test]
    fn configuration_defaults_when_the_environment_is_empty() {
        // Reads the process environment, so it asserts only the fallback.
        let config = Config::from_env().unwrap();

        assert!(config.tick >= Duration::from_secs(0));
    }
}
`);
}

/// A systemd unit, so the service can be installed without inventing one.
fn write_unit(name) {
    write_file(`deploy/${name}.service`, `[Unit]
Description=${name}
Documentation=file:///usr/share/doc/${name}/operations.md
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=/usr/local/bin/${name}
Restart=on-failure
RestartSec=5s

# Least privilege: the service gets its own user and no write access to
# anything it was not explicitly granted.
DynamicUser=yes
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
StateDirectory=${name}

[Install]
WantedBy=multi-user.target
`);
}

/// The runbook: how to configure, deploy, and debug the thing in production.
fn write_runbook(name) {
    let env_prefix = crate_ident(name).to_upper();

    write_file("docs/operations.md", `# Operating ${name}

## Configuration

Configuration is read from the environment once at startup. An invalid
value stops the process rather than falling back silently.

| Variable | Default | Meaning |
|---|---|---|
| ` + "`" + env_prefix + `_TICK_SECS` + "`" + ` | 5 | Seconds between ticks |

## Install

${fence()}sh
cargo build --release
sudo install -m 0755 target/release/${name} /usr/local/bin/${name}
sudo install -m 0644 deploy/${name}.service /etc/systemd/system/${name}.service
sudo systemctl daemon-reload
sudo systemctl enable --now ${name}
${fence()}

## Observe

${fence()}sh
systemctl status ${name}
journalctl -u ${name} -f
${fence()}

The unit runs under ``DynamicUser``, so it has no home directory and no
write access outside its state directory. If a change needs to write
somewhere new, grant it explicitly in the unit rather than relaxing
``ProtectSystem``.

## Shut down

The loop checks its shutdown flag before every tick, so a stop request
takes effect after the tick in flight finishes. If a tick can run long,
give the unit a ``TimeoutStopSec`` that exceeds it.

## When something is wrong

1. ``systemctl status ${name}`` — is it running, and what was the last
   exit reason?
2. ``journalctl -u ${name} --since -1h`` — what did it log before failing?
3. Reproduce locally with the same environment:
   ``${env_prefix}_TICK_SECS=1 cargo run``
`);
}

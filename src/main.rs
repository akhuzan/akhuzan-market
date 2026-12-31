//! Command line: `akhuzan-market [--config PATH] [run|check|version|review …|buyer-review …|agent …|stop …|referrer …|backup …|verify …|app …|call …|chains …|mcp …|rank …]`.

use anyhow::{bail, Context, Result};
use std::path::PathBuf;

use akhuzan_market::app::{self, App};
use akhuzan_market::config::Config;
use akhuzan_market::{agents, backup, feedback, mcp, review, verify};

const USAGE: &str =
    "akhuzan-market [--config PATH] [run|check|version|review …|buyer-review …|agent …|stop …|referrer …|backup …|verify …|app …|call …|chains …|mcp …|rank …]

  run           start the server (default)
  check         validate the config, open the database, print what would be served
  version       print the version
  review        moderate listings (akhuzan-market review help)
  buyer-review  list or remove buyer reviews (akhuzan-market buyer-review help)
  agent         decide on buying agents' declarations (akhuzan-market agent help)
  stop          the addresses the market no longer shows or serves (akhuzan-market stop help)
  referrer      referrers who registered, and the share declarations posted for them (akhuzan-market referrer help)
  backup        encrypted backups: now, list, verify <file>, restore <file> --into <dir>
  verify        re-derive a published catalog from the chains: verify --catalog <file or URL> [--images]
  evidence      check a conversation exported for the judge, offline: evidence verify <file> [--signer 0x…]
  app           the Android app people download: app publish <file.apk> --code <n> --name <x.y.z>, app show
  mail          reach the configured mail service and sign in, sending nothing: mail check
  call          one request to the running service's operator interface: call GET|POST /admin/<path>, the body on stdin
  chains        read every chain once: what the market's steps cost now and the block interval: chains [--json]
  mcp           a read-only MCP server on stdin and stdout for AI agents: mcp --site <base URL> [--rpc <chain id>=<URL>]...
                (needs no config)
  rank          work the site's order of items or agents out again from its public files (akhuzan-market rank help;
                needs no config)

The config path defaults to ./config.toml, or $AKHUZAN_MARKET_CONFIG when set.";

const TEST_WARNING: &str = "WARNING: TEST FACILITY ON. test.admit_unmarked takes postings without the market block or the \
                            Akhuzan guild into the catalog, auto-passed, without pictures. Never use it for a public site.";

#[tokio::main]
async fn main() {
    // Everything this process creates (database, pictures, backups, data files) is private to
    // its user unless made otherwise on purpose.
    #[cfg(unix)]
    // SAFETY: umask only sets the process's file-creation mask; it cannot fail.
    unsafe {
        libc::umask(0o077);
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    match real_main().await {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("akhuzan-market: {e:#}");
            std::process::exit(1);
        }
    }
}

/// Ok(false): the command ran and its answer is "no" (verify found a difference).
async fn real_main() -> Result<bool> {
    let mut args = std::env::args().skip(1);
    let mut config_path = std::env::var("AKHUZAN_MARKET_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("config.toml"));
    let mut cmd = "run".to_string();
    let mut rest: Vec<String> = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" | "-c" => config_path = PathBuf::from(args.next().context("--config needs a path")?),
            "-h" | "--help" | "help" => {
                println!("{USAGE}");
                return Ok(true);
            }
            "run" | "check" | "version" => cmd = a,
            "review" | "buyer-review" | "agent" | "stop" | "referrer" | "backup" | "verify" | "evidence" | "mcp" | "app" | "call" | "notify" | "mail"
            | "chains" | "rank" => {
                cmd = a;
                rest = args.by_ref().collect();
            }
            other => bail!("unknown argument {other}\n\n{USAGE}"),
        }
    }
    if cmd == "version" {
        println!("akhuzan-market {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if cmd == "mcp" {
        // stdout carries the protocol; logs stay on stderr.
        mcp::run(&mcp::parse_args(&rest)?).await?;
        return Ok(true);
    }
    if cmd == "rank" {
        akhuzan_market::ranking::run_cli(&rest)?;
        return Ok(true);
    }
    let cfg = Config::load(&config_path)?;
    if cfg.admit_unmarked {
        eprintln!("{TEST_WARNING}");
    }
    match cmd.as_str() {
        "check" => check(cfg).map(|_| true),
        "review" => review::run(&cfg, &rest).map(|_| true),
        "buyer-review" => feedback::run(&cfg, &rest).map(|_| true),
        "agent" => agents::run_agent(&cfg, &rest).map(|_| true),
        "stop" => agents::run_stop(&cfg, &rest).map(|_| true),
        "referrer" => akhuzan_market::referrers::run(&cfg, &rest).map(|_| true),
        "notify" => akhuzan_market::notify::run_cli(&cfg, &rest).map(|_| true),
        "app" => akhuzan_market::phone::run_cli(&cfg, &rest).map(|_| true),
        "mail" => akhuzan_market::mail::run_cli(&cfg, &rest).await.map(|_| true),
        "backup" => backup::run(&cfg, &rest).map(|_| true),
        "evidence" => akhuzan_market::transcript::run(&cfg, &rest),
        "chains" => akhuzan_market::fees::run_cli(&cfg, &rest).await,
        "call" => akhuzan_market::admin::run_call(&cfg, &rest).await,
        "verify" => {
            let (catalog, images) = verify::parse_args(&rest)?;
            verify::run(&cfg, &catalog, images).await
        }
        _ => run(cfg).await.map(|_| true),
    }
}

fn check(cfg: Config) -> Result<()> {
    let app = App::open(cfg)?;
    let c = &app.cfg;
    let index = c.web_dir.join("index.html");
    println!("listen       {}", c.listen);
    println!("site         {} (sign-in domain {})", c.site_origin, c.domain());
    println!(
        "front end    {} -> /{}",
        c.web_dir.display(),
        if index.is_file() { "" } else { "  (no index.html)" }
    );
    println!("data files   {} -> /data/", c.public_dir().display());
    println!("pictures     {} -> /img/", c.img_dir().display());
    println!("database     {}", c.db_path().display());
    if c.admin_token.is_empty() {
        println!("admin        off (no admin_token)");
    } else {
        println!("admin        {} (bearer token; reach it through an SSH tunnel)", c.admin_listen);
    }
    println!(
        "visitors     {}",
        if c.client_ip_header.is_empty() {
            "counted by TCP peer".to_string()
        } else {
            format!("counted by the {} header on requests from loopback, else by TCP peer", c.client_ip_header)
        }
    );
    match c.backup.key {
        None => println!("backups      off: {}", backup::NO_KEY),
        Some(_) if c.backup.every_hours == 0 => println!("backups      on demand only, keep {}, in {}", c.backup.keep, c.backup_dir().display()),
        Some(_) => println!(
            "backups      every {} h, keep {}, in {}",
            c.backup.every_hours,
            c.backup.keep,
            c.backup_dir().display()
        ),
    }
    println!("connect-src  'self'{}", c.connect_origins().iter().map(|s| format!(" {s}")).collect::<String>());
    if c.sample {
        println!(
            "mode         sample: serving {} without reading any chain",
            c.public_dir().join("catalog.json").display()
        );
    } else {
        println!("guild        {} {}", c.guild.address, c.guild.name);
        for ch in &c.chains {
            println!(
                "chain        {} id {}: board from {}, logic from {}, {} confirmations, every {} s; {} log endpoint(s), {} node(s), {} for browsers",
                ch.key,
                ch.id,
                ch.board_from,
                ch.logic_from,
                ch.confirmations,
                ch.poll_secs,
                ch.logs.len(),
                ch.rpc.len(),
                ch.browser_rpc.len()
            );
        }
        if c.chains.is_empty() {
            println!("chains       none configured: no catalog will be published");
        }
        println!("referrers    {}", c.referrers.len());
    }
    if c.admit_unmarked {
        println!("{TEST_WARNING}");
    }
    println!("config ok");
    Ok(())
}

async fn run(cfg: Config) -> Result<()> {
    let listen = cfg.listen.clone();
    let app = App::open(cfg)?;
    let listener = tokio::net::TcpListener::bind(&listen).await.with_context(|| format!("binding {listen}"))?;
    let admin = if app.cfg.admin_token.is_empty() {
        tracing::info!("no admin_token: the admin listener is off");
        None
    } else {
        let a = &app.cfg.admin_listen;
        let l = tokio::net::TcpListener::bind(a)
            .await
            .with_context(|| format!("binding the admin listener {a}"))?;
        tracing::info!(admin = %a, "admin listener on");
        Some(l)
    };
    tracing::info!(listen = %listen, site = %app.cfg.site_origin, "serving");
    app::serve(app, listener, admin, shutdown()).await?;
    tracing::info!("stopped");
    Ok(())
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = term => {}
    }
}

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::args::ParsedArgs;
use crate::config::Config;
use crate::mount::workdir;
use crate::plugins;
use crate::settings;
use crate::sockets::{Forwards, SocketHub};
use crate::ssh::{claude_command, forwarded_env, helper_command, shell_quote};
use crate::text::text;
use crate::tools::Workspace;
use crate::userconfig::{Delivery, UserConfig};

pub fn is_tty() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    #[cfg(windows)]
    return status.code().unwrap_or(1);
    #[cfg(unix)]
    {
    use std::os::unix::process::ExitStatusExt;
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
    }
}

pub async fn passthrough(config: &Config, argv: &[String], cwd: &Path) -> anyhow::Result<i32> {
    let hub = SocketHub::new()?;
    let mut forwards = Forwards::new();
    let desktop = hub.serve_desktop(&mut forwards, opener(config))?;
    let script = workdir::enter_with_desktop(cwd, &forwards, &desktop, config.browser.is_some());
    let result = run_remote(config, forwards, claude_command(config, &script, argv)).await;
    hub.close();
    result
}

#[cfg(unix)]
pub async fn browse(config: &Config, url: Option<&str>, prefix: &str) -> anyhow::Result<i32> {
    let Some(opener) = opener(config) else {
        anyhow::bail!(text!(
            format!("No browser is chosen for the remote machine's links. Choose one with `claudette {prefix}setup`."),
            format!("尚未为远程机器的链接选择浏览器。请用 `claudette {prefix}setup` 选择。"),
        ));
    };
    let hub = SocketHub::new()?;
    let mut forwards = Forwards::new();
    let desktop = hub.serve_desktop(&mut forwards, Some(opener.clone()))?;
    let script = workdir::with_desktop(&forwards, &desktop, true);
    let open = std::iter::once("xdg-open".to_owned()).chain(url.map(shell_quote)).collect::<Vec<_>>().join(" ");
    let code = run_remote(config, forwards, helper_command(&script, &open)).await;
    hub.close();
    let code = code?;
    if code == 0 {
        let host = &config.host;
        eprintln!(
            "{}",
            text!(
                format!("The browser goes online through {host} until you quit it or press Ctrl-C here."),
                format!("在你退出浏览器或在这里按 Ctrl-C 之前，浏览器经由 {host} 联网。"),
            )
        );
        wait_for_quit(&opener).await?;
    }
    Ok(code)
}

#[cfg(unix)]
async fn wait_for_quit(opener: &viahost::Opener) -> anyhow::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let (mut int, mut term, mut hup) = (signal(SignalKind::interrupt())?, signal(SignalKind::terminate())?, signal(SignalKind::hangup())?);
    loop {
        tokio::select! {
            _ = int.recv() => return Ok(()),
            _ = term.recv() => return Ok(()),
            _ = hup.recv() => return Ok(()),
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                if !opener.window_open().unwrap_or(false) {
                    return Ok(());
                }
            }
        }
    }
}

#[cfg(unix)]
fn opener(config: &Config) -> Option<Arc<viahost::Opener>> {
    let window = match config.browser? {
        crate::config::Browser::Managed => viahost::Window::Managed,
        crate::config::Browser::Installed => viahost::Window::Installed,
    };
    Some(Arc::new(viahost::Opener::new(browser_store(), viahost::Remote { host: config.host.clone(), ssh: config.ssh.clone() }, window)))
}

#[cfg(unix)]
pub fn browser_store() -> viahost::Store {
    let prefix = crate::config::prefix().unwrap_or_else(|_| "+".into());
    viahost::Store {
        app: "claudette".into(),
        dir: crate::config::claudette_dir().join("browser"),
        setup_command: format!("claudette {prefix}setup"),
        managed_hint: format!("`claudette {prefix}setup` can switch to the managed browser"),
    }
}

#[cfg(windows)]
fn opener(_config: &Config) -> Option<Arc<crate::sockets::BrowserOpener>> {
    None
}

async fn run_remote(config: &Config, mut forwards: Forwards, command: String) -> anyhow::Result<i32> {
    let env = forwarded_env(std::env::vars(), &config.forward_env, config.forward_claude_env);
    let tty = is_tty();
    let spec = crate::tunnel::Spec {
        run: forwards.run.clone(),
        command,
        sockets: crate::tunnel::socket_pairs(&forwards),
        files: std::mem::take(&mut forwards.files),
        pty: if tty { Some(crate::tunnel::terminal_size().unwrap_or((24, 80))) } else { None },
        env: env.into_iter().map(|(k, v)| (k, serde_json::Value::String(v))).collect(),
    };
    let (_deliveries, inbox) = tokio::sync::mpsc::unbounded_channel();
    let (tunnel, output) = crate::tunnel::Tunnel::start(config, spec, inbox).await?;
    let code = tunnel.attach_stdio(output, tty).await;
    tunnel.finish().await;
    code
}

#[cfg(unix)]
fn recorded_marketplace_paths() -> Vec<PathBuf> {
    let user = settings::user_dir();
    let read = |p: PathBuf| std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let known = read(user.join("plugins/known_marketplaces.json"));
    let declared = read(user.join("settings.json")).and_then(|s| s.get("extraKnownMarketplaces").cloned());
    let mut paths: Vec<PathBuf> = [known, declared]
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_object().cloned())
        .flat_map(|m| m.into_values())
        .filter_map(|m| m.get("source").and_then(|s| s.get("path")).and_then(|p| p.as_str()).map(PathBuf::from))
        .filter(|p| p.is_absolute() && p.exists() && !p.starts_with(&user))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

#[cfg(unix)]
pub async fn plugin_command(config: &Config, argv: &[String], cwd: &Path) -> anyhow::Result<i32> {
    let hub = SocketHub::new()?;
    let mut forwards = Forwards::new();
    let remote = workdir::store_dir(&forwards.run);
    let mut paths = recorded_marketplace_paths();
    let mut args = argv.to_vec();
    for arg in args.iter_mut().skip(1) {
        let looks_like_path = ["/", "./", "../", "~/"].iter().any(|p| arg.starts_with(p)) || arg == "." || arg == "..";
        if !looks_like_path {
            continue;
        }
        let expanded = match arg.strip_prefix("~/") {
            Some(rest) => crate::config::home().join(rest),
            None => cwd.join(&*arg),
        };
        let Ok(local) = expanded.canonicalize() else { continue };
        let n = paths.iter().position(|p| *p == local).unwrap_or_else(|| {
            paths.push(local);
            paths.len() - 1
        });
        *arg = format!("{remote}/paths/{n}");
    }
    let stage = Arc::new(crate::mount::store::Stage::new(cwd, &paths, &remote)?);
    let socket = hub.serve_store(&mut forwards, stage.clone())?;
    let script = workdir::store(&forwards, &socket);
    let result = run_remote(config, forwards, claude_command(config, &script, &args)).await;
    hub.close();
    drop(stage);
    result
}

pub struct Delivered {
    pub sftp: String,
    pub user: Option<String>,
    pub sessions: String,
    pub plugins: Option<String>,
    pub config: Delivery,
    pub desktop: String,
    pub links: bool,
    pub settings: Option<serde_json::Map<String, serde_json::Value>>,
}

pub fn deliver(hub: &SocketHub, forwards: &mut Forwards, args: &mut ParsedArgs, ws: &Arc<Workspace>, config: &Config) -> anyhow::Result<Delivered> {
    let sources = settings::Sources::of(args);
    let cwd = ws.root.as_path();
    let (sftp, callbacks) = hub.serve_workspace(forwards, ws)?;
    let user = if sources.user { hub.serve_user_content(forwards)? } else { None };
    let sessions = hub.serve_sessions(forwards, cwd, &args.rest)?;
    let enabled = plugins::enabled(cwd, args);
    plugins::add_servers(args, &enabled, cwd);
    let options = plugins::remote_options(&enabled);
    let mut settings = args.settings.clone();
    if let Some(s) = settings.as_mut() {
        settings::PLUGIN_KEYS.iter().chain(&["pluginConfigs"]).for_each(|k| drop(s.remove(*k)));
    }
    if !options.is_empty() {
        settings.get_or_insert_default().insert("pluginConfigs".into(), serde_json::Value::Object(options));
    }
    let plugins = hub.serve_plugins(forwards, enabled, callbacks.clone())?;
    let desktop = hub.serve_desktop(forwards, opener(config))?;
    let config_socket = hub.serve_user_config(forwards, Arc::new(UserConfig::new(callbacks)))?;
    Ok(Delivered { sftp, user, sessions, plugins, config: config_socket, desktop, links: config.browser.is_some(), settings })
}

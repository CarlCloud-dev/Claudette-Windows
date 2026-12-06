use std::path::Path;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{LocalListener, LocalStream, RawMode, Signals, terminal_size};

#[cfg(unix)]
pub use tokio::net::{UnixListener as LocalListener, UnixStream as LocalStream};

// These signal values are the Linux values used on the wire by the remote PTY.
#[cfg(windows)]
pub const INTERRUPT: i32 = 2;
#[cfg(windows)]
pub const TERMINATE: i32 = 15;
#[cfg(unix)]
pub const INTERRUPT: i32 = libc::SIGINT;
#[cfg(unix)]
pub const TERMINATE: i32 = libc::SIGTERM;

#[cfg(unix)]
pub struct Signals {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
    hangup: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Signals {
    pub fn new() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    pub async fn next(&mut self) -> i32 {
        tokio::select! {
            _ = self.interrupt.recv() => INTERRUPT,
            _ = self.terminate.recv() => TERMINATE,
            _ = self.hangup.recv() => libc::SIGHUP,
        }
    }
}

pub fn make_run_directory(root: &Path) -> anyhow::Result<std::path::PathBuf> {
    let prefix = format!("claudette-{}-", std::process::id());
    #[cfg(unix)]
    return Ok(nix::unistd::mkdtemp(&root.join(format!("{prefix}XXXXXX")))?);
    #[cfg(windows)]
    Ok(tempfile::Builder::new().prefix(&prefix).tempdir_in(root)?.keep())
}

pub fn canonical_path_string(path: &Path) -> String {
    let value = path.canonicalize().unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        if let Some(drive) = value.strip_prefix(r"\\?\").filter(|p| p.as_bytes().get(1) == Some(&b':')) {
            return drive.to_owned();
        }
    }
    value
}

#[cfg(windows)]
pub fn powershell() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|root| root.join(r"Microsoft\WindowsApps\pwsh.exe"))
        .filter(|path| path.is_file())
    {
        return path;
    }
    std::path::PathBuf::from("pwsh.exe")
}

pub fn script_command(script: &str) -> tokio::process::Command {
    #[cfg(unix)]
    {
        let mut cmd = tokio::process::Command::new("sh");
        cmd.arg("-c").arg(script);
        cmd
    }
    #[cfg(windows)]
    {
        use base64::Engine;
        let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut cmd = tokio::process::Command::new(powershell());
        cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand"])
            .arg(base64::engine::general_purpose::STANDARD.encode(utf16));
        cmd
    }
}

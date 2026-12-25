use std::io;
use std::num::NonZeroUsize;
use std::process::Stdio;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio_util::sync::CancellationToken;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::*;

use super::{ToolDefinition, ToolOutcome, ToolResult, Workspace, opt_bool, opt_num, str_arg};
use crate::json::Object;

const OUTPUT_BYTES: usize = 120_000;

// The job owns this command's descendants, including native programs launched
// by PowerShell. Dropping its handle also stops them when the session exits.
struct Job(NonZeroUsize);

impl Job {
    fn new() -> io::Result<Self> {
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        let job = Self(NonZeroUsize::new(handle as usize).ok_or_else(io::Error::last_os_error)?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(handle, JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32)
        };
        if ok == 0 { return Err(io::Error::last_os_error()); }
        Ok(job)
    }

    fn attach(&self, child: &tokio::process::Child) -> io::Result<()> {
        let handle = child.raw_handle().ok_or(io::ErrorKind::NotFound)?;
        let ok = unsafe { AssignProcessToJobObject(self.0.get() as HANDLE, handle) };
        if ok == 0 { return Err(io::Error::last_os_error()); }
        Ok(())
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0.get() as HANDLE) };
    }
}

pub fn kill_all_commands() {}

async fn read_output(mut pipe: impl AsyncRead + Unpin) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        let n = pipe.read(&mut chunk).await?;
        if n == 0 { return Ok(bytes); }
        bytes.extend_from_slice(&chunk[..n.min(OUTPUT_BYTES.saturating_sub(bytes.len()))]);
    }
}

pub fn definition() -> ToolDefinition {
    ToolDefinition {
        name: "Bash",
        description: "Execute a foreground PowerShell 7 command in the Windows workspace. Use PowerShell syntax and Windows paths. Prefer Read, Edit, Write, Glob and Grep for file operations.".into(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "PowerShell command" },
                "timeout": { "type": "number", "description": "Timeout in milliseconds, maximum 600000" },
                "description": { "type": "string" },
                "run_in_background": { "type": "boolean", "description": "Foreground execution only on Windows" }
            },
            "required": ["command"],
            "additionalProperties": false
        }),
        annotations: None,
    }
}

pub async fn run(input: &Object, ws: &Workspace, cancel: &CancellationToken) -> ToolOutcome {
    let script = str_arg(input, "command")?;
    if opt_bool(input, "run_in_background")?.unwrap_or(false) {
        return Ok(ToolResult::fail("This Windows build supports foreground PowerShell commands."));
    }
    let timeout = opt_num(input, "timeout")?.map_or(120_000, |t| (t as u64).clamp(1000, 600_000));
    let output = execute(script, ws, cancel, Duration::from_millis(timeout)).await;
    Ok(output.unwrap_or_else(|error| ToolResult::fail(error.to_string())))
}

async fn execute(script: &str, ws: &Workspace, cancel: &CancellationToken, timeout: Duration) -> io::Result<ToolResult> {
    let job = Job::new()?;
    let cwd = ws.cwd();
    // Wait for a single byte before invoking the command so children cannot
    // start before the PowerShell process is in the job.
    let wrapped = format!(
        "$null = [Console]::OpenStandardInput().ReadByte()\n[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n& {{\n{script}\n}}\nif (-not $?) {{ if ($LASTEXITCODE) {{ exit $LASTEXITCODE }}; exit 1 }}"
    );
    let mut child = crate::platform::script_command(&wrapped)
        .current_dir(if cwd.is_dir() { cwd } else { ws.root.clone() })
        .envs(crate::settings::local_env().iter().map(|(name, value)| (name, value)))
        .env("CLAUDECODE", "1").env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .kill_on_drop(true).spawn()?;
    job.attach(&child)?;
    use tokio::io::AsyncWriteExt;
    child.stdin.take().expect("piped").write_all(&[1]).await?;
    let stdout = tokio::spawn(read_output(child.stdout.take().expect("piped")));
    let stderr = tokio::spawn(read_output(child.stderr.take().expect("piped")));
    let status = tokio::select! {
        status = child.wait() => Some(status?),
        _ = cancel.cancelled() => None,
        _ = tokio::time::sleep(timeout) => None,
    };
    drop(job);
    if status.is_none() { let _ = child.wait().await; }
    let out = stdout.await.map_err(io::Error::other)??;
    let err = stderr.await.map_err(io::Error::other)??;
    let out = String::from_utf8_lossy(&out);
    let err = String::from_utf8_lossy(&err);
    let stdout = out.trim_end();
    let stderr = err.trim_end();
    let text = [stdout, stderr].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    Ok(match status {
        Some(status) if status.success() => ToolResult::ok(text).with_output(json!({
            "stdout": stdout, "stderr": stderr, "interrupted": false
        })),
        Some(status) => ToolResult::fail(format!("Exit code {}\n{text}", status.code().unwrap_or(1)).trim_end()),
        None if cancel.is_cancelled() => ToolResult::fail(format!("{text}\nCommand was interrupted")),
        None => ToolResult::fail(format!("{text}\nCommand timed out after {} ms", timeout.as_millis())),
    })
}

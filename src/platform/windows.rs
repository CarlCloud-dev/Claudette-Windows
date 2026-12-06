use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use tokio::io::{DuplexStream, duplex};
use tokio::sync::mpsc;
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Console::*;

// Remote socket IDs are multiplexed over SSH. Their Windows endpoints only need
// to communicate inside the client, where no listener or pipe ACL is necessary.
type Endpoints = HashMap<PathBuf, mpsc::Sender<DuplexStream>>;
static ENDPOINTS: LazyLock<Mutex<Endpoints>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub struct LocalListener {
    path: PathBuf,
    receiver: tokio::sync::Mutex<mpsc::Receiver<DuplexStream>>,
}

impl LocalListener {
    pub fn bind(path: &Path) -> io::Result<Self> {
        let mut endpoints = ENDPOINTS.lock().unwrap();
        if endpoints.contains_key(path) {
            return Err(io::ErrorKind::AddrInUse.into());
        }
        let (sender, receiver) = mpsc::channel(32);
        endpoints.insert(path.to_path_buf(), sender);
        Ok(Self { path: path.to_path_buf(), receiver: tokio::sync::Mutex::new(receiver) })
    }

    pub async fn accept(&self) -> io::Result<(DuplexStream, ())> {
        self.receiver.lock().await.recv().await.map(|stream| (stream, ()))
            .ok_or_else(|| io::ErrorKind::NotConnected.into())
    }
}

impl Drop for LocalListener {
    fn drop(&mut self) {
        ENDPOINTS.lock().unwrap().remove(&self.path);
    }
}

pub struct LocalStream;

impl LocalStream {
    pub async fn connect(path: impl AsRef<Path>) -> io::Result<DuplexStream> {
        let sender = ENDPOINTS.lock().unwrap().get(path.as_ref()).cloned()
            .ok_or(io::ErrorKind::NotFound)?;
        let (client, server) = duplex(64 * 1024);
        sender.send(server).await.map_err(|_| io::ErrorKind::NotConnected)?;
        Ok(client)
    }
}

pub struct Signals {
    interrupt: tokio::signal::windows::CtrlC,
    close: tokio::signal::windows::CtrlClose,
}

impl Signals {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            interrupt: tokio::signal::windows::ctrl_c()?,
            close: tokio::signal::windows::ctrl_close()?,
        })
    }

    pub async fn next(&mut self) -> i32 {
        tokio::select! {
            _ = self.interrupt.recv() => super::INTERRUPT,
            _ = self.close.recv() => super::TERMINATE,
        }
    }
}

fn console_handle(which: u32) -> Option<HANDLE> {
    let handle = unsafe { GetStdHandle(which) };
    (!handle.is_null() && handle != INVALID_HANDLE_VALUE).then_some(handle)
}

fn mode(handle: HANDLE) -> Option<u32> {
    let mut value = 0;
    (unsafe { GetConsoleMode(handle, &mut value) } != 0).then_some(value)
}

pub fn terminal_size() -> Option<(u16, u16)> {
    let output = console_handle(STD_OUTPUT_HANDLE)?;
    let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
    if unsafe { GetConsoleScreenBufferInfo(output, &mut info) } == 0 {
        return None;
    }
    let window = info.srWindow;
    Some(((window.Bottom - window.Top + 1) as u16, (window.Right - window.Left + 1) as u16))
}

pub struct RawMode {
    input: u32,
    output: u32,
}

impl RawMode {
    pub fn enter() -> Option<Self> {
        let input = console_handle(STD_INPUT_HANDLE)?;
        let output = console_handle(STD_OUTPUT_HANDLE)?;
        let saved = Self { input: mode(input)?, output: mode(output)? };
        let raw = (saved.input | ENABLE_VIRTUAL_TERMINAL_INPUT)
            & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT | ENABLE_QUICK_EDIT_MODE);
        if unsafe { SetConsoleMode(input, raw | ENABLE_EXTENDED_FLAGS) } == 0 {
            return None;
        }
        if unsafe { SetConsoleMode(output, saved.output | ENABLE_VIRTUAL_TERMINAL_PROCESSING) } == 0 {
            return None;
        }
        Some(saved)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if let Some(input) = console_handle(STD_INPUT_HANDLE) {
            unsafe { SetConsoleMode(input, self.input) };
        }
        if let Some(output) = console_handle(STD_OUTPUT_HANDLE) {
            unsafe { SetConsoleMode(output, self.output) };
        }
    }
}

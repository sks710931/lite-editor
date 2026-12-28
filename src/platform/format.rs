//! On-demand external formatter child-process execution with stdin/stdout piping,
//! bounded reads, hidden Windows console, and clean timeout termination (`F6.2`, `R1.2.3`).

use std::fmt;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use iced::futures::channel::oneshot;

use crate::core::format::{FormatterSpec, MAX_FORMAT_BYTES, summarize_stderr};

/// Windows creation flag preventing a flashing console window when spawning CLI tools.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Bound formatter stdout to prevent runaway tools from exhausting RAM (`R1.2.8`).
const MAX_STDOUT_BYTES: u64 = (MAX_FORMAT_BYTES + 2 * 1024 * 1024) as u64;
/// Bound formatter stderr capture (only a single-line summary is displayed).
const MAX_STDERR_BYTES: u64 = 64 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Structured failure from running an external formatter process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    NotFound(String),
    TimedOut { program: String, timeout_ms: u64 },
    Failed { program: String, detail: String },
    InvalidUtf8(String),
    Io { program: String, detail: String },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::NotFound(p) => {
                write!(
                    f,
                    "Formatter '{p}' not found on PATH (configure in settings.json)"
                )
            }
            FormatError::TimedOut {
                program,
                timeout_ms,
            } => {
                let secs = (*timeout_ms as f64) / 1000.0;
                write!(f, "Formatter '{program}' timed out after {secs:.1}s")
            }
            FormatError::Failed { program, detail } => {
                write!(f, "Format failed ({program}): {detail}")
            }
            FormatError::InvalidUtf8(p) => {
                write!(f, "Formatter '{p}' returned invalid UTF-8 output")
            }
            FormatError::Io { program, detail } => {
                write!(f, "Could not run formatter '{program}': {detail}")
            }
        }
    }
}

/// Run an external formatter synchronously with stdin/stdout piping and a hard timeout.
///
/// Must be called off the UI thread (see [`run_formatter_async`]).
pub fn run_formatter(
    spec: &FormatterSpec,
    input: &str,
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<String, FormatError> {
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = cwd
        && dir.is_dir()
    {
        cmd.current_dir(dir);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => FormatError::NotFound(spec.program.clone()),
        _ => FormatError::Io {
            program: spec.program.clone(),
            detail: e.to_string(),
        },
    })?;

    let stdin_handle = child.stdin.take();
    let stdout_handle = child.stdout.take();
    let stderr_handle = child.stderr.take();

    // Write stdin and drain stdout/stderr concurrently so large buffers never deadlock pipes.
    let input_bytes = input.as_bytes().to_vec();
    let writer = thread::spawn(move || {
        if let Some(mut stdin) = stdin_handle {
            let _ = stdin.write_all(&input_bytes);
            let _ = stdin.flush();
        }
    });

    let out_reader = thread::spawn(move || -> Vec<u8> {
        let mut buf = Vec::new();
        if let Some(stdout) = stdout_handle {
            let _ = stdout.take(MAX_STDOUT_BYTES).read_to_end(&mut buf);
        }
        buf
    });

    let err_reader = thread::spawn(move || -> Vec<u8> {
        let mut buf = Vec::new();
        if let Some(stderr) = stderr_handle {
            let _ = stderr.take(MAX_STDERR_BYTES).read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                thread::sleep(POLL_INTERVAL.min(remaining));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = writer.join();
                let _ = out_reader.join();
                let _ = err_reader.join();
                return Err(FormatError::Io {
                    program: spec.program.clone(),
                    detail: e.to_string(),
                });
            }
        }
    };

    let _ = writer.join();
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();

    let Some(status) = status else {
        return Err(FormatError::TimedOut {
            program: spec.program.clone(),
            timeout_ms: timeout.as_millis() as u64,
        });
    };

    if !status.success() {
        let stderr_text = String::from_utf8_lossy(&stderr);
        return Err(FormatError::Failed {
            program: spec.program.clone(),
            detail: summarize_stderr(&stderr_text),
        });
    }

    String::from_utf8(stdout).map_err(|_| FormatError::InvalidUtf8(spec.program.clone()))
}

/// Spawn [`run_formatter`] on a dedicated background thread and resolve asynchronously.
pub async fn run_formatter_async(
    spec: FormatterSpec,
    input: String,
    cwd: Option<PathBuf>,
    timeout: Duration,
) -> Result<String, String> {
    let (tx, rx) = oneshot::channel();
    thread::spawn(move || {
        let res = run_formatter(&spec, &input, cwd.as_deref(), timeout).map_err(|e| e.to_string());
        let _ = tx.send(res);
    });
    rx.await
        .unwrap_or_else(|_| Err("Formatter worker terminated unexpectedly".into()))
}

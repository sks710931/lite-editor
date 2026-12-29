//! Command-line argument parsing for one-off flags and startup paths.

use std::path::PathBuf;

use super::Renderer;

/// One-off override from the process args: `--renderer cpu|gpu` or `--renderer=cpu|gpu`.
/// Not saved to the settings file.
pub fn renderer_from_args() -> Option<Renderer> {
    parse_renderer(std::env::args().skip(1))
}

/// Positional (non-flag) process args: paths of a folder and/or file to open.
pub fn path_args() -> Vec<PathBuf> {
    parse_paths(std::env::args().skip(1))
}

/// Whether `--no-restore` was passed (skips startup backup recovery for benchmarks/tests).
pub fn no_restore_from_args() -> bool {
    parse_no_restore(std::env::args().skip(1))
}

/// Optional `--backup-dir <path>` override (primarily for isolated recovery tests).
pub fn backup_dir_from_args() -> Option<PathBuf> {
    parse_backup_dir(std::env::args().skip(1))
}

/// Extract a `--renderer` override from an iterator of argument strings.
pub fn parse_renderer<I, S>(args: I) -> Option<Renderer>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let a = arg.as_ref();
        if let Some(v) = a.strip_prefix("--renderer=") {
            return Renderer::parse(v);
        }
        if a == "--renderer" {
            return iter.next().and_then(|v| Renderer::parse(v.as_ref()));
        }
    }
    None
}

/// Check whether `--no-restore` is present in an argument list.
pub fn parse_no_restore<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|a| a.as_ref() == "--no-restore")
}

/// Extract an optional `--backup-dir <path>` or `--backup-dir=<path>` override.
pub fn parse_backup_dir<I, S>(args: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let a = arg.as_ref();
        if let Some(v) = a.strip_prefix("--backup-dir=")
            && !v.is_empty()
        {
            return Some(PathBuf::from(v));
        }
        if a == "--backup-dir" {
            return iter
                .next()
                .map(|v| PathBuf::from(v.as_ref()))
                .filter(|p| !p.as_os_str().is_empty());
        }
    }
    None
}

/// Extract positional path arguments, skipping known flags and their values.
pub fn parse_paths<I, S>(args: I) -> Vec<PathBuf>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let a = arg.as_ref();
        if a == "--renderer" || a == "--backup-dir" {
            let _ = iter.next();
            continue;
        }
        if a.starts_with("--") {
            continue;
        }
        out.push(PathBuf::from(a));
    }
    out
}

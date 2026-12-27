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
        if a == "--renderer" {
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

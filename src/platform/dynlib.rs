//! On-demand Win32 shared-library (`grammar.dll`) loader for Tree-sitter grammars (`F5.3`, `F8.2`).
//!
//! Isolates `LoadLibraryW`, `GetProcAddress`, and RAII `FreeLibrary` teardown inside
//! `src/platform/` so `src/syntax/` and `src/plugins/` stay 100% safe, platform-neutral Rust.

use std::ffi::CString;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use tree_sitter::Language;
use tree_sitter_language::LanguageFn;

/// RAII handle owning a loaded native shared library (`HMODULE`), calling `FreeLibrary` on drop.
///
/// Must outlive every [`Language`], [`tree_sitter::Query`], and [`tree_sitter::Tree`] constructed
/// from its exported grammar symbol.
pub struct GrammarLibrary {
    #[cfg(windows)]
    raw_handle: usize,
}

impl fmt::Debug for GrammarLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GrammarLibrary").finish_non_exhaustive()
    }
}

impl Drop for GrammarLibrary {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.raw_handle != 0 {
            use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
            // SAFETY: `self.raw_handle` was returned by a successful `LoadLibraryW` call and
            // is owned uniquely by this `GrammarLibrary` (`Arc`-shared across dependent syntax
            // objects that drop their `Tree`, `Query`, and `Language` fields before this guard).
            unsafe {
                let _ = FreeLibrary(self.raw_handle as HMODULE);
            }
        }
    }
}

/// Loaded Tree-sitter [`Language`] paired with its owning [`GrammarLibrary`] guard.
#[derive(Debug, Clone)]
pub struct LoadedGrammar {
    pub language: Language,
    pub library: Arc<GrammarLibrary>,
}

/// Dynamically load a Tree-sitter grammar shared library (`dll_path`) and resolve `symbol`
/// (e.g. `"tree_sitter_rust"`), validating non-null output and ABI compatibility.
pub fn load_tree_sitter_grammar(dll_path: &Path, symbol: &str) -> Result<LoadedGrammar, String> {
    if !dll_path.is_file() {
        return Err(format!(
            "grammar library not found: '{}'",
            dll_path.display()
        ));
    }
    let c_symbol = CString::new(symbol)
        .map_err(|_| format!("grammar symbol '{symbol}' contains an interior NUL byte"))?;

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        let wide_path: Vec<u16> = dll_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: `wide_path` is a valid NUL-terminated UTF-16 string pointing to an existing file.
        let module = unsafe { LoadLibraryW(wide_path.as_ptr()) };
        if module.is_null() {
            // SAFETY: `GetLastError` reads thread-local Win32 error state with no preconditions.
            let code = unsafe { GetLastError() };
            return Err(format!(
                "LoadLibraryW failed for '{}' (Win32 error {code})",
                dll_path.display()
            ));
        }
        // Wrap immediately in `Arc<GrammarLibrary>` so any early error below calls `FreeLibrary`.
        let library = Arc::new(GrammarLibrary {
            raw_handle: module as usize,
        });

        // SAFETY: `module` is a live `HMODULE` and `c_symbol` is a valid NUL-terminated C string.
        let proc = unsafe { GetProcAddress(module, c_symbol.as_ptr().cast()) };
        let Some(proc_fn) = proc else {
            return Err(format!(
                "symbol '{symbol}' not exported by '{}'",
                dll_path.display()
            ));
        };

        // SAFETY: Tree-sitter grammar entrypoints have the C signature
        // `extern "C" fn() -> *const TSLanguage` with no parameters. We verify the returned
        // pointer is non-null and check ABI compatibility before returning `Language`.
        let language = unsafe {
            let raw_factory: unsafe extern "C" fn() -> *const () = std::mem::transmute(proc_fn);
            let lang_ptr = raw_factory();
            if lang_ptr.is_null() {
                return Err(format!(
                    "grammar factory '{symbol}' in '{}' returned NULL",
                    dll_path.display()
                ));
            }
            Language::new(LanguageFn::from_raw(raw_factory))
        };

        let abi = language.abi_version();
        if !(tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION..=tree_sitter::LANGUAGE_VERSION)
            .contains(&abi)
        {
            return Err(format!(
                "grammar '{}' ABI version {abi} is outside supported range {}..={}",
                dll_path.display(),
                tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION,
                tree_sitter::LANGUAGE_VERSION
            ));
        }

        Ok(LoadedGrammar { language, library })
    }

    #[cfg(not(windows))]
    {
        let _ = c_symbol;
        Err("dynamic grammar loading is currently implemented for Windows only".into())
    }
}

//! Zed extension for UW: starts `uw lsp` over stdio.
//!
//! The `uw` executable is taken from Zed's settings when one is given
//! (`"lsp": { "uw-lsp": { "binary": { "path": "C:/.../uw.exe" } } }`), else from
//! the worktree's PATH.

use zed_extension_api::{self as zed, settings::LspSettings, Result};

/// Absolute `uw` path recorded at install time (empty in the repository copy).
const INSTALLED_UW: &str = include_str!("../uw-path.txt");

struct UwExtension;

impl zed::Extension for UwExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree(language_server_id.as_ref(), worktree)
            .ok()
            .and_then(|settings| settings.binary);
        let configured = binary
            .as_ref()
            .and_then(|b| b.path.clone())
            .filter(|path| !path.trim().is_empty());
        // `uw install-editor zed --local-grammar` writes the `uw` it found into
        // uw-path.txt; it is the last resort when Zed's shell PATH has no `uw`
        // (on Windows Zed reads PATH from a PowerShell run that profiles can break).
        let installed = INSTALLED_UW.trim();
        let command = match configured {
            Some(path) => path,
            None => worktree
                .which("uw")
                .or_else(|| worktree.which("uw.exe"))
                .or_else(|| (!installed.is_empty()).then(|| installed.to_string()))
                .ok_or_else(|| {
                    "uw not found: add the `uw` executable to PATH and restart Zed, or set \
                     lsp.uw-lsp.binary.path in Zed's settings"
                        .to_string()
                })?,
        };
        let args = binary
            .as_ref()
            .and_then(|b| b.arguments.clone())
            .unwrap_or_else(|| vec!["lsp".to_string()]);
        let mut env = worktree.shell_env();
        if let Some(extra) = binary.and_then(|b| b.env) {
            env.extend(extra);
        }
        Ok(zed::Command { command, args, env })
    }
}

zed::register_extension!(UwExtension);

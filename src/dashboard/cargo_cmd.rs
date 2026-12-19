//! Seleção de toolchain para os jobs `cargo` do hub.
//!
//! Em Windows sem `link.exe` (MSVC), o `cargo` filho do dashboard herdava o
//! default do rustup e falhava ao compilar crates nativas. Onda 0 documentou
//! o fallback `+nightly-x86_64-pc-windows-gnu` (`docs/ONDA0_FECHAMENTO_2026-12-18.md`).

use std::path::PathBuf;
use std::process::Command;

/// Toolchain GNU nightly usada quando o linker MSVC falta.
pub const GNU_NIGHTLY: &str = "nightly-x86_64-pc-windows-gnu";
/// Fallback se a nightly GNU não estiver instalada.
pub const GNU_STABLE: &str = "stable-x86_64-pc-windows-gnu";

/// Entrada pura do seletor (testável sem spawn).
#[derive(Clone, Debug, Default)]
pub struct CargoLaunchInput {
    /// `AETHER_CARGO_TOOLCHAIN` (vence tudo).
    pub aether_toolchain: Option<String>,
    /// `RUSTUP_TOOLCHAIN` já definido pelo operador.
    pub rustup_toolchain: Option<String>,
    /// Host Windows.
    pub windows: bool,
    /// `link.exe` visível no PATH.
    pub msvc_link: bool,
    /// Toolchain `nightly-x86_64-pc-windows-gnu` instalada.
    pub gnu_nightly: bool,
    /// Toolchain `stable-x86_64-pc-windows-gnu` instalada.
    pub gnu_stable: bool,
}

/// Decide o prefixo `+toolchain` (sem o `+`). `None` = cargo default.
pub fn resolve_toolchain(input: &CargoLaunchInput) -> Option<String> {
    if let Some(raw) = input.aether_toolchain.as_deref() {
        let trimmed = raw.trim().trim_start_matches('+');
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if input
        .rustup_toolchain
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
    {
        return None;
    }
    if input.windows && !input.msvc_link {
        if input.gnu_nightly {
            return Some(GNU_NIGHTLY.to_string());
        }
        if input.gnu_stable {
            return Some(GNU_STABLE.to_string());
        }
    }
    None
}

/// Lê o ambiente real do processo.
pub fn detect_input() -> CargoLaunchInput {
    CargoLaunchInput {
        aether_toolchain: env_nonempty("AETHER_CARGO_TOOLCHAIN"),
        rustup_toolchain: env_nonempty("RUSTUP_TOOLCHAIN"),
        windows: cfg!(windows),
        msvc_link: msvc_link_on_path(),
        gnu_nightly: toolchain_installed(GNU_NIGHTLY),
        gnu_stable: toolchain_installed(GNU_STABLE),
    }
}

/// Constrói `(Command, rótulo)` lendo o ambiente apenas uma vez.
pub fn cargo_command_and_note() -> (Command, String) {
    let mut cmd = Command::new("cargo");
    match resolve_toolchain(&detect_input()) {
        Some(tc) => {
            cmd.arg(format!("+{tc}"));
            let note = format!("cargo +{tc}");
            (cmd, note)
        }
        None => (cmd, "cargo (toolchain default)".into()),
    }
}

/// Rejeita `link.exe` do Git for Windows / MSYS2 / Cygwin (coreutils `link`,
/// não o linker MSVC).
pub fn is_msvc_link_path(path: &std::path::Path) -> bool {
    let norm = path
        .to_string_lossy()
        .to_ascii_lowercase()
        .replace('\\', "/");
    if !(norm.ends_with("/link.exe") || norm == "link.exe") {
        return false;
    }
    if norm.contains("/usr/bin/")
        || norm.contains("/git/")
        || norm.contains("/msys")
        || norm.contains("/cygwin")
        || norm.contains("/mingw")
    {
        return false;
    }
    norm.contains("/msvc/")
        || norm.contains("/vc/tools/")
        || norm.contains("/visual studio/")
        || norm.contains("/buildtools/")
        || norm.contains("microsoft visual studio")
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().and_then(|v| {
        let t = v.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    })
}

fn msvc_link_on_path() -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join("link.exe");
        candidate.is_file() && (is_msvc_link_path(&candidate) || dir.join("cl.exe").is_file())
    })
}

fn toolchain_installed(name: &str) -> bool {
    rustup_toolchains_dir()
        .map(|root| root.join(name).join("bin").join(cargo_bin_name()).is_file())
        .unwrap_or(false)
}

fn cargo_bin_name() -> &'static str {
    if cfg!(windows) {
        "cargo.exe"
    } else {
        "cargo"
    }
}

fn rustup_toolchains_dir() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("RUSTUP_HOME") {
        return Some(PathBuf::from(home).join("toolchains"));
    }
    let user = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(user).join(".rustup").join("toolchains"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> CargoLaunchInput {
        CargoLaunchInput {
            windows: true,
            msvc_link: false,
            gnu_nightly: true,
            gnu_stable: true,
            ..CargoLaunchInput::default()
        }
    }

    #[test]
    fn aether_toolchain_vence_e_tira_mais() {
        let mut input = base();
        input.aether_toolchain = Some("+stable-x86_64-pc-windows-gnu".into());
        input.rustup_toolchain = Some("nightly-x86_64-pc-windows-msvc".into());
        assert_eq!(
            resolve_toolchain(&input).as_deref(),
            Some("stable-x86_64-pc-windows-gnu")
        );
    }

    #[test]
    fn rustup_toolchain_do_operador_nao_e_sobrescrito() {
        let mut input = base();
        input.rustup_toolchain = Some("stable-x86_64-pc-windows-msvc".into());
        assert_eq!(resolve_toolchain(&input), None);
    }

    #[test]
    fn windows_sem_msvc_escolhe_gnu_nightly() {
        let input = base();
        assert_eq!(resolve_toolchain(&input).as_deref(), Some(GNU_NIGHTLY));
    }

    #[test]
    fn windows_sem_msvc_cai_para_gnu_stable() {
        let mut input = base();
        input.gnu_nightly = false;
        assert_eq!(resolve_toolchain(&input).as_deref(), Some(GNU_STABLE));
    }

    #[test]
    fn com_msvc_nao_forca_gnu() {
        let mut input = base();
        input.msvc_link = true;
        assert_eq!(resolve_toolchain(&input), None);
    }

    #[test]
    fn fora_do_windows_nao_forca_gnu() {
        let mut input = base();
        input.windows = false;
        assert_eq!(resolve_toolchain(&input), None);
    }

    #[test]
    fn rejeita_link_coreutils_e_aceita_msvc() {
        use std::path::Path;
        assert!(!is_msvc_link_path(Path::new(
            r"C:\Program Files\Git\usr\bin\link.exe"
        )));
        assert!(!is_msvc_link_path(Path::new(r"C:\msys64\usr\bin\link.exe")));
        assert!(is_msvc_link_path(Path::new(
            r"C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.40.33807\bin\Hostx64\x64\link.exe"
        )));
    }
}

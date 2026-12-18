//! T-FS — leitura/escrita sob `sandbox_root` (A4 / G-A4).
//!
//! Paths são resolvidos de forma canônica; traversal (`..`) e escape da raiz
//! viram `ToolError::Precondition`. Symlinks que saem da raiz também negam.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

/// Cap de leitura/snapshot de `fs.read` e `fs.write` (bytes).
pub const MAX_FS_READ_BYTES: usize = 1 << 20;

/// Abre `path` sem seguir symlink no componente final (V-11).
pub(crate) fn open_nofollow(
    path: &Path,
    write: bool,
    create_new: bool,
) -> std::io::Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    if write {
        opts.write(true);
        if create_new {
            opts.create_new(true);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(unix_nofollow_flag());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: abre o link/reparse point em si, nunca
        // o alvo (symlink/junction para fora da sandbox).
        opts.custom_flags(0x0020_0000);
    }
    opts.open(path)
}

#[cfg(unix)]
fn unix_nofollow_flag() -> std::os::raw::c_int {
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "solaris",
        target_os = "illumos"
    ))]
    {
        0x20000
    }
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ))]
    {
        0x0100
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "solaris",
        target_os = "illumos",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    )))]
    {
        0
    }
}

/// Metadados do handle j? aberto: arquivo regular, fora de symlink, dentro da raiz.
pub(crate) fn validate_open_file(
    file: &std::fs::File,
    path: &Path,
    root: &Path,
) -> Result<(), ToolError> {
    let meta = file
        .metadata()
        .map_err(|e| ToolError::Failed(e.to_string()))?;
    let ft = meta.file_type();
    if ft.is_symlink() || !ft.is_file() {
        return Err(ToolError::Precondition(
            "fs: caminho nao e arquivo regular (symlink/dir/dispositivo recusado)".into(),
        ));
    }
    let root_canon = std::fs::canonicalize(root).map_err(|e| ToolError::Failed(e.to_string()))?;
    let real = std::fs::canonicalize(path).map_err(|e| ToolError::Failed(e.to_string()))?;
    if !real.starts_with(&root_canon) {
        return Err(ToolError::Precondition(
            "fs: caminho escapa da sandbox apos abertura (TOCTOU/symlink)".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let path_meta =
            std::fs::symlink_metadata(path).map_err(|e| ToolError::Failed(e.to_string()))?;
        if path_meta.file_type().is_symlink()
            || path_meta.dev() != meta.dev()
            || path_meta.ino() != meta.ino()
        {
            return Err(ToolError::Precondition(
                "fs: arquivo mudou entre resolucao e leitura (TOCTOU)".into(),
            ));
        }
    }
    Ok(())
}

/// Escrita atômica (tmp único + `sync_all` + `rename`) com crash-consistency.
/// Não deixa arquivo truncado se houver queda no meio da escrita.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("aether");
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

/// Restaura ou remove um arquivo de forma segura (V-11: sem seguir symlink,
/// validando handle aberto contra o diretório pai).
pub(crate) fn restore_file_safe(path: &Path, prev: Option<&[u8]>) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    match prev {
        Some(bytes) => {
            let mut file = match open_nofollow(path, true, false) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    open_nofollow(path, true, true).map_err(|e| e.to_string())?
                }
                Err(e) => return Err(e.to_string()),
            };
            validate_open_file(&file, path, parent).map_err(|e| e.to_string())?;
            file.set_len(0).map_err(|e| e.to_string())?;
            file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            file.write_all(bytes).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            Ok(())
        }
        None => {
            match std::fs::symlink_metadata(path) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                        return Err(
                            "fs_restore: caminho nao e arquivo regular (symlink/dir recusado)"
                                .into(),
                        );
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.to_string()),
            }
            match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
    }
}

fn read_capped<R: Read>(reader: R, max: usize) -> Result<Vec<u8>, ToolError> {
    let mut buf = Vec::new();
    reader
        .take((max as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| ToolError::Failed(e.to_string()))?;
    if buf.len() > max {
        return Err(ToolError::Precondition(format!(
            "fs: arquivo excede cap de {max} bytes"
        )));
    }
    Ok(buf)
}

use crate::agent::tool::{
    Cost, Effect, Goal, GoalKind, Risk, Tool, ToolContext, ToolError, ToolOutcome, ToolSchema,
    WorldState, AUTHORITY_QUARANTINE,
};
use crate::agent::{Claim, ExpertId, WorldPolicy};
use crate::core::certificate::Provenance;

/// Resolve `rel` sob `root` sem permitir escape. Retorna caminho canônico.
pub fn resolve_sandbox_path(root: &Path, rel: &str) -> Result<PathBuf, ToolError> {
    if rel.trim().is_empty() {
        return Err(ToolError::InvalidArgs("path vazio".into()));
    }
    let raw = Path::new(rel);
    if raw.is_absolute() {
        return Err(ToolError::Precondition(
            "path absoluto fora da sandbox".into(),
        ));
    }
    for c in raw.components() {
        match c {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(ToolError::Precondition(
                    "path com traversal ou prefixo inválido".into(),
                ));
            }
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| {
        let _ = std::fs::create_dir_all(root);
        std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
    });
    let joined = root.join(raw);
    // `PathBuf::push` no Windows troca a base quando o caminho empurrado tem
    // prefixo de unidade (ex.: `a\C:\con` vira `C:con`, relativo à unidade).
    // `components()` de `raw` não expõe esse prefixo no meio do caminho, então
    // a checagem é sobre o resultado do join antes de qualquer canonicalização.
    if !joined.starts_with(&root) {
        return Err(ToolError::Precondition("path com prefixo inválido".into()));
    }
    // Canonicaliza o ancestral existente mais próximo. Um symlink no meio
    // (`a -> fora`, alvo `a/b/c`) não pode escapar só porque `a/b` não existe.
    let mut probe: &Path = &joined;
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    loop {
        if let Ok(canon) = std::fs::canonicalize(probe) {
            if !canon.starts_with(&root) {
                return Err(ToolError::Precondition(
                    "path escapa da sandbox (symlink)".into(),
                ));
            }
            let mut out = canon;
            for &part in rest.iter().rev() {
                out.push(part);
            }
            // `push` também troca a base quando um componente carrega prefixo
            // de unidade (ex.: "C:"); a garantia é o resultado final.
            if !out.starts_with(&root) {
                return Err(ToolError::Precondition(
                    "path escapa da sandbox (prefixo)".into(),
                ));
            }
            return Ok(out);
        }
        match (probe.file_name(), probe.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                probe = parent;
            }
            _ => {
                return Err(ToolError::Precondition(
                    "sandbox sem ancestral existente".into(),
                ))
            }
        }
    }
}

/// `fs.read`
#[derive(Debug)]
pub struct FsReadTool {
    root: PathBuf,
}

impl FsReadTool {
    /// Nova tool com a política de mundo.
    pub fn new(policy: &WorldPolicy) -> Self {
        Self {
            root: policy.sandbox_root.clone(),
        }
    }
}

impl Tool for FsReadTool {
    fn name(&self) -> &'static str {
        "fs.read"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: "fs.read",
            description: "lê arquivo relativo à sandbox_root",
            args: &["path"],
            kinds: &[GoalKind::Retrieve, GoalKind::Answer],
        }
    }

    fn cost(&self) -> Cost {
        Cost::local(2.0)
    }

    fn risk(&self) -> Risk {
        Risk::Medium
    }

    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.path.is_some()
            && (goal.relation.as_deref() == Some("fs.read")
                || goal.kind == GoalKind::Retrieve && goal.url.is_none() && goal.mcp_name.is_none())
        {
            if goal.relation.as_deref() == Some("fs.read") {
                1.0
            } else {
                0.4
            }
        } else {
            0.0
        }
    }

    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0 && goal.path.is_some()
    }

    fn dry_run(&self, goal: &Goal, _ctx: &ToolContext) -> Result<(), ToolError> {
        let path = goal
            .path
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("path ausente".into()))?;
        let _ = resolve_sandbox_path(&self.root, path)?;
        Ok(())
    }

    fn call(&mut self, goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        let rel = goal
            .path
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("path ausente".into()))?;
        let path = resolve_sandbox_path(&self.root, rel)?;
        let file =
            open_nofollow(&path, false, false).map_err(|e| ToolError::Failed(e.to_string()))?;
        validate_open_file(&file, &path, &self.root)?;
        let bytes = read_capped(file, MAX_FS_READ_BYTES)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let preview: String = text.chars().take(2_048).collect();
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                path.display().to_string(),
                "fs.read",
                preview,
                1.0,
                AUTHORITY_QUARANTINE,
                ExpertId::Memory,
                Provenance::Inferred,
            )],
            confidence: 1.0,
            detail: format!(
                "fs.read ok scope={:?} trace={} bytes={}",
                ctx.scope,
                ctx.trace_id,
                bytes.len()
            ),
            ..ToolOutcome::default()
        })
    }
}

/// `fs.write`
#[derive(Debug)]
pub struct FsWriteTool {
    root: PathBuf,
}

impl FsWriteTool {
    /// Nova tool com a política de mundo.
    pub fn new(policy: &WorldPolicy) -> Self {
        Self {
            root: policy.sandbox_root.clone(),
        }
    }
}

impl Tool for FsWriteTool {
    fn name(&self) -> &'static str {
        "fs.write"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: "fs.write",
            description: "escreve arquivo relativo à sandbox_root (corpo em query)",
            args: &["path", "query"],
            kinds: &[GoalKind::Act],
        }
    }

    fn cost(&self) -> Cost {
        Cost::local(3.0)
    }

    fn risk(&self) -> Risk {
        Risk::Medium
    }

    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.path.is_some() && goal.relation.as_deref() == Some("fs.write") {
            1.0
        } else {
            0.0
        }
    }

    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0
    }

    fn dry_run(&self, goal: &Goal, _ctx: &ToolContext) -> Result<(), ToolError> {
        let path = goal
            .path
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("path ausente".into()))?;
        let _ = resolve_sandbox_path(&self.root, path)?;
        Ok(())
    }

    fn planned_effects(&self, goal: &Goal) -> Vec<Effect> {
        let path = goal.path.clone().unwrap_or_default();
        vec![Effect::FsWrite { path, prev: None }]
    }

    fn call(&mut self, goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        let rel = goal
            .path
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("path ausente".into()))?;
        let body = goal.query.as_deref().unwrap_or("");
        let path = resolve_sandbox_path(&self.root, rel)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| ToolError::Failed(e.to_string()))?;
        }
        // V-11: nunca segue symlink; snapshot prev com cap antes de truncar.
        let (mut file, existed) = match open_nofollow(&path, true, false) {
            Ok(f) => (f, true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                open_nofollow(&path, true, true).map_err(|e| ToolError::Failed(e.to_string()))?,
                false,
            ),
            Err(e) => return Err(ToolError::Failed(e.to_string())),
        };
        validate_open_file(&file, &path, &self.root)?;
        let prev = if existed {
            file.seek(SeekFrom::Start(0))
                .map_err(|e| ToolError::Failed(e.to_string()))?;
            Some(read_capped(&mut file, MAX_FS_READ_BYTES)?)
        } else {
            None
        };
        file.seek(SeekFrom::Start(0))
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        file.set_len(0)
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        file.write_all(body.as_bytes())
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        let abs = path.display().to_string();
        ctx.push_effect(Effect::FsWrite {
            path: abs.clone(),
            prev,
        });
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                abs,
                "fs.write",
                format!("{} bytes", body.len()),
                1.0,
                AUTHORITY_QUARANTINE,
                ExpertId::Memory,
                Provenance::Inferred,
            )],
            confidence: 1.0,
            detail: format!(
                "fs.write ok scope={:?} trace={} auth_cap={}",
                ctx.scope, ctx.trace_id, AUTHORITY_QUARANTINE
            ),
            ..ToolOutcome::default()
        })
    }
}

//! Leitura zero-copy do contrato `S0Snapshot v1` (80 B) por memória mapeada.
//!
//! O contrato binário continua sendo o de [`crate::core::s0_snapshot`]:
//! `AES0`, little-endian, CRC-32 IEEE em `[0..76]`, `reconcile` tipado
//! (`OlderTick` / `SameTickDifferentDigest`) e **nunca** LWW. Este módulo só
//! troca a leitura por arquivo por uma view mapeada.
//!
//! # Invariantes
//!
//! * O mapeamento é **somente leitura** (`PAGE_READONLY` / `FILE_MAP_READ`).
//! * O tamanho mapeado é exatamente [`SNAPSHOT_BYTES`] (80) e o arquivo precisa
//!   ter pelo menos isso — verificado em [`MappedS0::open`].
//! * `std::ptr::copy_nonoverlapping` lê de uma view válida por `self.len`
//!   bytes, mantida viva pelo handle do arquivo enquanto `MappedS0` existir.
//! * A escrita do produtor continua sendo `tmp + rename` (ou escrita in-place
//!   validada por CRC na leitura); o leitor nunca interpreta quadro parcial:
//!   [`S0Snapshot::decode`] rejeita magic/CRC inválidos.
//!
//! `unsafe` fica confinado a este módulo de `src/platform/` (o crate nega
//! `unsafe_code` na raiz e este módulo o habilita explicitamente).

#![allow(unsafe_code)] // FFI de mmap; invariantes acima.

use std::path::{Path, PathBuf};

use crate::core::s0_snapshot::{S0Snapshot, SNAPSHOT_BYTES};

#[cfg(windows)]
use std::fs::File;
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, RawHandle};

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileMappingW(
        h_file: RawHandle,
        attributes: *const core::ffi::c_void,
        protect: u32,
        size_high: u32,
        size_low: u32,
        name: *const u16,
    ) -> RawHandle;
    fn MapViewOfFile(
        mapping: RawHandle,
        access: u32,
        offset_high: u32,
        offset_low: u32,
        bytes: usize,
    ) -> *mut core::ffi::c_void;
    fn UnmapViewOfFile(base: *const core::ffi::c_void) -> i32;
    fn CloseHandle(object: RawHandle) -> i32;
}

/// `PAGE_READONLY` (winnt.h).
#[cfg(windows)]
const PAGE_READONLY: u32 = 0x02;
/// `FILE_MAP_READ` (memoryapi.h).
#[cfg(windows)]
const FILE_MAP_READ: u32 = 0x0004;

/// View somente-leitura do `S0Snapshot` publicado.
pub struct MappedS0 {
    #[cfg(windows)]
    ptr: *const u8,
    #[cfg(windows)]
    mapping: RawHandle,
    #[cfg(windows)]
    _file: File,
    path: PathBuf,
}

// SAFETY: a view é somente leitura e o dono (`MappedS0`) mantém o mapeamento
// vivo; compartilhar entre threads só permite leituras concorrentes.
unsafe impl Send for MappedS0 {}
unsafe impl Sync for MappedS0 {}

impl std::fmt::Debug for MappedS0 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MappedS0")
            .field("path", &self.path)
            .field("bytes", &SNAPSHOT_BYTES)
            .finish()
    }
}

impl MappedS0 {
    /// Mapeia o arquivo `path` (precisa ter ao menos 80 B).
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        #[cfg(windows)]
        {
            let file = File::open(&path)?;
            let len = file.metadata()?.len() as usize;
            if len < SNAPSHOT_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("S0 tem {len} B; esperado >= {SNAPSHOT_BYTES}"),
                ));
            }
            let mapping = unsafe {
                CreateFileMappingW(
                    file.as_raw_handle(),
                    std::ptr::null(),
                    PAGE_READONLY,
                    0,
                    0,
                    std::ptr::null(),
                )
            };
            if mapping.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let ptr =
                unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, SNAPSHOT_BYTES) } as *const u8;
            if ptr.is_null() {
                let err = std::io::Error::last_os_error();
                unsafe {
                    CloseHandle(mapping);
                }
                return Err(err);
            }
            Ok(Self {
                ptr,
                mapping,
                _file: file,
                path,
            })
        }
        #[cfg(not(windows))]
        {
            let len = std::fs::metadata(&path)?.len() as usize;
            if len < SNAPSHOT_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "S0 curto",
                ));
            }
            Ok(Self { path })
        }
    }

    /// Caminho mapeado.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Copia os 80 B da view (sem decodificar).
    pub fn read_bytes(&self) -> Option<[u8; SNAPSHOT_BYTES]> {
        #[cfg(windows)]
        {
            let mut out = [0u8; SNAPSHOT_BYTES];
            // SAFETY: `ptr` é válido por `SNAPSHOT_BYTES` (mapeado acima) e não
            // se sobrepõe a `out` (buffer local).
            unsafe {
                std::ptr::copy_nonoverlapping(self.ptr, out.as_mut_ptr(), SNAPSHOT_BYTES);
            }
            Some(out)
        }
        #[cfg(not(windows))]
        {
            // Fallback sem mmap: leitura por arquivo (documentada, não zero-copy).
            let raw = std::fs::read(&self.path).ok()?;
            raw.get(..SNAPSHOT_BYTES)?.try_into().ok()
        }
    }

    /// Lê e valida o contrato (`magic`, versão, tamanho, CRC).
    pub fn read(&self) -> Option<S0Snapshot> {
        S0Snapshot::decode(&self.read_bytes()?)
    }
}

#[cfg(windows)]
impl Drop for MappedS0 {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`mapping` foram criados por MapViewOfFile/
        // CreateFileMappingW e são liberados uma única vez aqui.
        unsafe {
            UnmapViewOfFile(self.ptr as *const core::ffi::c_void);
            CloseHandle(self.mapping);
        }
    }
}

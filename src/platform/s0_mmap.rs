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
    fn OpenFileMappingW(desired_access: u32, inherit: i32, name: *const u16) -> RawHandle;
}

/// `PAGE_READONLY` (winnt.h).
#[cfg(windows)]
const PAGE_READONLY: u32 = 0x02;
/// `FILE_MAP_READ` (memoryapi.h).
#[cfg(windows)]
const FILE_MAP_READ: u32 = 0x0004;
/// `PAGE_READWRITE` (winnt.h).
#[cfg(windows)]
const PAGE_READWRITE: u32 = 0x04;
/// `FILE_MAP_ALL_ACCESS` (memoryapi.h).
#[cfg(windows)]
const FILE_MAP_ALL_ACCESS: u32 = 0x000F_001F;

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

// ---------------------------------------------------------------------------
// Frame v2 em memória compartilhada (seqlock, escritor único)
// ---------------------------------------------------------------------------

/// Nome do segmento do frame v2 (sessão local).
pub const SHARED_FRAME_NAME: &str = "Local\\AetherFrameV2";
/// Bytes do segmento: sequência (8) + frame v2 (112) + folga.
pub const SHARED_FRAME_BYTES: usize = 128;
/// Offset do frame após o contador de sequência.
const SHARED_FRAME_OFFSET: usize = 8;
/// Tipo do frame v2 (mesmo contrato do arquivo).
pub type SharedFrame = [u8; crate::platform::state_bridge::FRAME_V2_BYTES];

/// Escritor único do frame v2 em memória compartilhada.
///
/// `write` não faz syscall: publica com seqlock (sequência ímpar durante a
/// cópia, par ao terminar). O leitor valida a sequência e descarta leitura
/// rasgada.
#[derive(Debug)]
pub struct SharedFrameWriter {
    #[cfg(windows)]
    mapping: RawHandle,
    #[cfg(windows)]
    ptr: *mut u8,
}

// SAFETY: o escritor é único e o segmento é mapeado RW; enviar entre threads
// não cria um segundo escritor.
unsafe impl Send for SharedFrameWriter {}

impl SharedFrameWriter {
    /// Cria (ou reabre) o segmento nomeado.
    pub fn create(name: &str) -> std::io::Result<Self> {
        #[cfg(windows)]
        {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mapping = unsafe {
                CreateFileMappingW(
                    (-1isize) as RawHandle,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    SHARED_FRAME_BYTES as u32,
                    wide.as_ptr(),
                )
            };
            if mapping.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let ptr = unsafe {
                MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, SHARED_FRAME_BYTES)
            } as *mut u8;
            if ptr.is_null() {
                let err = std::io::Error::last_os_error();
                unsafe { CloseHandle(mapping) };
                return Err(err);
            }
            // Sequência par (estado estável) no início.
            unsafe {
                (*(ptr as *const std::sync::atomic::AtomicU64))
                    .store(0, std::sync::atomic::Ordering::Release)
            };
            Ok(Self { mapping, ptr })
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Ok(Self {})
        }
    }

    /// Publica um frame sem syscall.
    pub fn write(&mut self, frame: &SharedFrame) {
        #[cfg(windows)]
        {
            use std::sync::atomic::Ordering;
            let seq = unsafe { &*(self.ptr as *const std::sync::atomic::AtomicU64) };
            seq.fetch_add(1, Ordering::AcqRel);
            // SAFETY: `ptr + 8` cabe `FRAME_V2_BYTES` (segmento de 128 B) e é
            // exclusivo do escritor único.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    frame.as_ptr(),
                    self.ptr.add(SHARED_FRAME_OFFSET),
                    frame.len(),
                )
            };
            seq.fetch_add(1, Ordering::Release);
        }
        #[cfg(not(windows))]
        {
            let _ = frame;
        }
    }
}

#[cfg(windows)]
impl Drop for SharedFrameWriter {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`mapping` vieram de MapViewOfFile/CreateFileMappingW.
        unsafe {
            UnmapViewOfFile(self.ptr as *const core::ffi::c_void);
            CloseHandle(self.mapping);
        }
    }
}

/// Leitor do frame v2 compartilhado (valida o seqlock).
#[derive(Debug)]
pub struct SharedFrameReader {
    #[cfg(windows)]
    mapping: RawHandle,
    #[cfg(windows)]
    ptr: *const u8,
}

// SAFETY: a view do leitor é somente leitura.
unsafe impl Send for SharedFrameReader {}
unsafe impl Sync for SharedFrameReader {}

impl SharedFrameReader {
    /// Abre o segmento existente.
    pub fn open(name: &str) -> std::io::Result<Self> {
        #[cfg(windows)]
        {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mapping = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr()) };
            if mapping.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let ptr = unsafe {
                MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, SHARED_FRAME_BYTES)
            } as *const u8;
            if ptr.is_null() {
                let err = std::io::Error::last_os_error();
                unsafe { CloseHandle(mapping) };
                return Err(err);
            }
            Ok(Self { mapping, ptr })
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Ok(Self {})
        }
    }

    /// Lê um frame estável; `None` se a leitura foi rasgada ou não há frame.
    pub fn read(&self) -> Option<SharedFrame> {
        #[cfg(windows)]
        {
            use std::sync::atomic::Ordering;
            let seq = unsafe { &*(self.ptr as *const std::sync::atomic::AtomicU64) };
            for _ in 0..4 {
                let before = seq.load(Ordering::Acquire);
                if before == 0 || before & 1 != 0 {
                    continue;
                }
                let mut out = [0u8; crate::platform::state_bridge::FRAME_V2_BYTES];
                // SAFETY: `ptr + 8` é legível por 112 B (segmento de 128 B).
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        self.ptr.add(SHARED_FRAME_OFFSET),
                        out.as_mut_ptr(),
                        out.len(),
                    )
                };
                if seq.load(Ordering::Acquire) == before {
                    return Some(out);
                }
            }
            None
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

#[cfg(windows)]
impl Drop for SharedFrameReader {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`mapping` vieram de MapViewOfFile/OpenFileMappingW.
        unsafe {
            UnmapViewOfFile(self.ptr as *const core::ffi::c_void);
            CloseHandle(self.mapping);
        }
    }
}

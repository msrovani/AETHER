//! Atuador atômico de estado: frame binário de 32 bytes com CRC-32 IEEE.
//!
//! O governador grava `aether_state.bin` a cada 250 ms usando um buffer
//! pré-alocado e `rename` atômico (arquivo temporário no mesmo diretório).
//! Qualquer processo local (PowerShell, AutoHotkey, script) pode ler o frame
//! sem risco de ver escrita parcial.
//!
//! # Layout (little-endian)
//!
//! | Offset | Bytes | Campo | Tipo |
//! |---:|---:|---|---|
//! | 0 | 4 | `coherence_r` | f32 |
//! | 4 | 4 | `identity_confidence` | f32 |
//! | 8 | 4 | `free_energy` | f32 |
//! | 12 | 1 | `flow_regime` | u8 (0..=3) |
//! | 13 | 1 | `niche_role` | u8 (0..=2) |
//! | 14 | 2 | `lan_peers` | u16 |
//! | 16 | 4 | `cycle_us` (trabalho, sem cadência) | u32 |
//! | 20 | 4 | `period_us` (período ponta a ponta) | u32 |
//! | 24 | 4 | reservado (zeros) | — |
//! | 28 | 4 | `crc32` de `[0..28]` | u32 |
//!
//! Total: **32 bytes**.
//!
//! # `cycle_us` ≠ `period_us`
//!
//! `cycle_us` mede **trabalho** (sensores → decisão → frame) e nunca inclui o
//! `sleep` de cadência; `period_us` mede o intervalo **ponta a ponta** entre o
//! início de dois quadros, portanto inclui a espera. Publicar os dois é o único
//! jeito de distinguir "o motor está lento" de "a cadência está lenta". O frame
//! do ciclo `N` carrega o período medido do ciclo `N−1` (o período de `N` só
//! existe depois do `sleep`).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::core::s0_snapshot::{S0Snapshot, SNAPSHOT_BYTES, SNAPSHOT_CRC_SPAN, SNAPSHOT_MAGIC};
use crate::error::{AetherError, Result};

/// Tamanho fixo do frame publicado.
pub const STATE_BYTES: usize = 32;
/// Bytes cobertos pelo CRC.
pub const STATE_CRC_SPAN: usize = 28;
/// Intervalo de publicação.
pub const STATE_INTERVAL: Duration = Duration::from_millis(250);

/// `true` se o quadro `cycle` deve ser durável (`fsync`) na publicação
/// amortizada. `every == 0` desliga a amortização (sempre durável).
pub const fn sync_due(cycle: u64, every: u64) -> bool {
    every == 0 || cycle % every == 0
}

/// `true` se este quadro deve ser publicado no arquivo atômico.
///
/// `changed` (regime/papel/contradição/violação) força publicação imediata;
/// `interval == 0` publica todo quadro (tmpfs/RAM); em disco persistente o
/// default é `5` quadros (50 ms a 100 Hz), compatível com consumidores de
/// `max_age_s = 2.0` e com a janela de `CERT_WINDOW`.
pub const fn adaptive_due(interval: u64, frames: u64, changed: bool) -> bool {
    changed || interval == 0 || frames % interval == 0
}

/// Intervalo de publicação do frame v2 para o backend atual.
///
/// Em `tmpfs` (Linux, `/dev/shm`) o `rename` é barato: publica por quadro. Em
/// disco persistente (Windows/NTFS ou diretório comum) publica a cada 5
/// quadros; mudanças de estado continuam publicando na hora.
pub fn publish_interval() -> u64 {
    let dest = shared_frame_path();
    #[cfg(unix)]
    {
        if dest.starts_with("/dev/shm") {
            return 1;
        }
    }
    let _ = dest;
    5
}

/// CRC-32 IEEE (polinômio refletido `0xEDB8_8320`), sem tabela e sem alocação.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Entregáveis reais expostos ao consumo externo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GovernorState {
    /// Sincronia Kuramoto local + LAN em `[0, 1]`.
    pub coherence_r: f32,
    /// Similaridade da assinatura de cadência com a memória BAM.
    pub identity_confidence: f32,
    /// Surpresa variacional atual (energia livre esperada).
    pub free_energy: f32,
    /// `0 = Basal`, `1 = DeepFocus`, `2 = Vigilante`, `3 = Critico`.
    pub flow_regime: u8,
    /// `0 = Sentinel`, `1 = Architect`, `2 = Regulator`.
    pub niche_role: u8,
    /// Nós ativos descobertos por multicast na LAN.
    pub lan_peers: u16,
    /// Latência real do ciclo em microssegundos (só trabalho, sem cadência).
    pub cycle_us: u32,
    /// Período ponta a ponta entre quadros em microssegundos (inclui espera).
    pub period_us: u32,
}

impl GovernorState {
    /// Nome legível do regime de fluxo.
    pub const fn flow_label(&self) -> &'static str {
        match self.flow_regime {
            0 => "Basal",
            1 => "DeepFocus",
            2 => "Vigilante",
            _ => "Critico",
        }
    }

    /// Nome legível do papel ecológico.
    pub const fn role_label(&self) -> &'static str {
        match self.niche_role {
            0 => "Sentinel",
            1 => "Architect",
            _ => "Regulator",
        }
    }

    /// Serializa o frame de 32 bytes (CRC nos últimos 4).
    pub fn encode(&self) -> [u8; STATE_BYTES] {
        let mut buf = [0u8; STATE_BYTES];
        buf[0..4].copy_from_slice(&self.coherence_r.to_le_bytes());
        buf[4..8].copy_from_slice(&self.identity_confidence.to_le_bytes());
        buf[8..12].copy_from_slice(&self.free_energy.to_le_bytes());
        buf[12] = self.flow_regime;
        buf[13] = self.niche_role;
        buf[14..16].copy_from_slice(&self.lan_peers.to_le_bytes());
        buf[16..20].copy_from_slice(&self.cycle_us.to_le_bytes());
        buf[20..24].copy_from_slice(&self.period_us.to_le_bytes());
        // buf[24..28] permanece zerado (reservado).
        let crc = crc32_ieee(&buf[..STATE_CRC_SPAN]);
        buf[STATE_CRC_SPAN..STATE_BYTES].copy_from_slice(&crc.to_le_bytes());
        buf
    }
}

/// Decodifica e valida o CRC de um frame de 32 bytes.
pub fn decode_state(buf: &[u8]) -> Option<GovernorState> {
    if buf.len() != STATE_BYTES {
        return None;
    }
    let want = u32::from_le_bytes([buf[28], buf[29], buf[30], buf[31]]);
    if crc32_ieee(&buf[..STATE_CRC_SPAN]) != want {
        return None;
    }
    let f32_at = |o: usize| f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
    let st = GovernorState {
        coherence_r: f32_at(0),
        identity_confidence: f32_at(4),
        free_energy: f32_at(8),
        flow_regime: buf[12],
        niche_role: buf[13],
        lan_peers: u16::from_le_bytes([buf[14], buf[15]]),
        cycle_us: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
        period_us: u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]),
    };
    let finite = st.coherence_r.is_finite()
        && st.identity_confidence.is_finite()
        && st.free_energy.is_finite();
    finite.then_some(st)
}

/// Diretório compartilhado onde os contratos binários são publicados.
///
/// Ordem de preferência: `AETHER_S0_DIR` (override de deploy/teste) →
/// `/dev/shm` quando existe (Linux: tmpfs, leitura de 80 B sem I/O de disco) →
/// `temp_dir()` (Windows/macOS, onde `/dev/shm` não existe). O nome dos
/// arquivos não muda, então publicador e leitores continuam casando.
pub fn shared_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("AETHER_S0_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let shm = PathBuf::from("/dev/shm");
    if shm.is_dir() {
        return shm;
    }
    std::env::temp_dir()
}

/// Caminho canônico do frame operacional (`<shared_dir>/aether_state.bin`).
pub fn default_state_path() -> PathBuf {
    shared_dir().join("aether_state.bin")
}

/// Lê um contrato publicado pelo próprio usuário.
///
/// O diretório compartilhado pode ser 1777 (`/dev/shm`): rejeita symlink e,
/// no Unix, arquivo de outro dono (CRC-32 não é MAC). O publicador é o mesmo
/// usuário do processo cognitivo.
pub fn read_shared(path: &Path) -> std::io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "contrato compartilhado: symlink ou não-arquivo",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let me = fs::metadata(std::env::current_exe()?)?.uid();
        if meta.uid() != me {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "contrato compartilhado de outro usuário",
            ));
        }
    }
    fs::read(path)
}

/// Nome de temporário imprevisível por instância/processo.
///
/// O diretório compartilhado pode ser 1777 (`/dev/shm`): um `.tmp` fixo era
/// alvo de symlink de outro usuário local. O nonce torna o caminho impossível
/// de pré-criar, e [`create_tmp`] nunca segue link.
fn unique_tmp(dest: &Path, file: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    dest.with_file_name(format!("{file}.{}.{nanos:x}.{seq}.tmp", std::process::id()))
}

/// Cria o temporário **sem seguir symlink** e sem sobrescrever arquivo alheio.
fn create_tmp(path: &Path) -> std::io::Result<fs::File> {
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(f) => Ok(f),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // Órfão do mesmo caminho não previsível: remove o link/arquivo e
            // recria. `remove_file` apaga o link, nunca o alvo.
            fs::remove_file(path)?;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
        }
        Err(e) => Err(e),
    }
}

/// Detecta erro transitório de compartilhamento no Windows (`ERROR_SHARING_VIOLATION` = 32
/// ou `ERROR_ACCESS_DENIED` = 5 durante leitura concorrente).
pub fn is_transient_sharing_error(err: &std::io::Error) -> bool {
    #[cfg(windows)]
    {
        matches!(err.raw_os_error(), Some(32) | Some(5))
    }
    #[cfg(not(windows))]
    {
        let _ = err;
        false
    }
}

/// `fs::rename` com retry curto no Windows para `ERROR_SHARING_VIOLATION` (leitor concorrente).
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    const MAX_ATTEMPTS: u32 = 6;
    for attempt in 0..MAX_ATTEMPTS {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if is_transient_sharing_error(&e) && attempt + 1 < MAX_ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(1 << attempt.min(3)));
            }
            Err(e) => {
                let _ = fs::remove_file(from);
                return Err(e);
            }
        }
    }
    unreachable!()
}

/// Lê e valida o frame de um caminho.
pub fn read_state_file(path: &Path) -> Result<GovernorState> {
    let raw = read_shared(path).map_err(AetherError::Io)?;
    decode_state(&raw).ok_or_else(|| {
        AetherError::Config(format!(
            "state bridge: {} nao tem {} bytes ou CRC-32 invalido",
            path.display(),
            STATE_BYTES
        ))
    })
}

/// Ponte de escrita atômica com buffer pré-alocado.
#[derive(Debug)]
pub struct StateBridge {
    dest: PathBuf,
    tmp: PathBuf,
    buf: [u8; STATE_BYTES],
    last_write: Option<Instant>,
    interval: Duration,
    writes: u64,
}

impl StateBridge {
    /// Cria a ponte para `dest` (ou o caminho canônico).
    pub fn new(dest: Option<PathBuf>) -> Result<Self> {
        let dest = dest.unwrap_or_else(default_state_path);
        let file = dest
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AetherError::Config("state bridge: caminho sem nome".into()))?;
        let tmp = unique_tmp(&dest, file);
        Ok(Self {
            dest,
            tmp,
            buf: [0u8; STATE_BYTES],
            last_write: None,
            interval: STATE_INTERVAL,
            writes: 0,
        })
    }

    /// Caminho de destino.
    pub fn path(&self) -> &Path {
        &self.dest
    }

    /// Quantas escritas atômicas já foram feitas.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    /// Ajusta o intervalo de publicação (padrão 250 ms).
    pub fn set_interval(&mut self, interval: Duration) {
        self.interval = interval;
    }

    /// Grava se o intervalo decorreu. `Ok(true)` = arquivo publicado.
    pub fn maybe_write(&mut self, state: &GovernorState) -> Result<bool> {
        let due = match self.last_write {
            None => true,
            Some(t) => t.elapsed() >= self.interval,
        };
        if !due {
            return Ok(false);
        }
        self.write_now(state)?;
        Ok(true)
    }

    /// Grava imediatamente (buffer + `rename` atômico).
    pub fn write_now(&mut self, state: &GovernorState) -> Result<()> {
        self.buf = state.encode();
        let mut f = create_tmp(&self.tmp).map_err(AetherError::Io)?;
        f.write_all(&self.buf).map_err(AetherError::Io)?;
        f.sync_all().map_err(AetherError::Io)?;
        drop(f);
        // `rename` substitui o destino de forma atômica (MoveFileEx no Windows).
        rename_with_retry(&self.tmp, &self.dest).map_err(AetherError::Io)?;
        self.last_write = Some(Instant::now());
        self.writes += 1;
        Ok(())
    }

    /// Remove um temporário órfão de execução anterior.
    pub fn clean_stale_tmp(&self) {
        let _ = fs::remove_file(&self.tmp);
    }
}

/// Caminho canônico do contrato `S0Snapshot v1` (`%TEMP%/aether_s0.bin`).
///
/// Arquivo **diferente** do frame operacional de 32 B: o `aether_state.bin`
/// é volátil (um quadro), o `aether_s0.bin` é o contrato estável para
/// consumidores externos (`NIXAIOS`, borda HTTP).
pub fn default_s0_path() -> PathBuf {
    shared_dir().join("aether_s0.bin")
}

/// Lê e valida o frame de 80 B do contrato `S0Snapshot v1`.
pub fn read_s0_file(path: &Path) -> Result<S0Snapshot> {
    let raw = read_shared(path).map_err(AetherError::Io)?;
    S0Snapshot::decode(&raw).ok_or_else(|| {
        AetherError::Config(format!(
            "s0 bridge: {} nao tem {} bytes, magic/version/CRC invalidos",
            path.display(),
            SNAPSHOT_BYTES
        ))
    })
}

/// Ponte de escrita atômica do contrato `S0Snapshot v1` (80 B).
///
/// Mesmo padrão do [`StateBridge`]: buffer pré-alocado + `rename` atômico a
/// cada [`STATE_INTERVAL`]. O digest (`cert_digest`) é a identidade do quadro
/// operacional de 32 B do mesmo tick — quem consome os dois arquivos confere
/// que estão falando do mesmo instante.
#[derive(Debug)]
pub struct S0Bridge {
    dest: PathBuf,
    tmp: PathBuf,
    buf: [u8; SNAPSHOT_BYTES],
    last_write: Option<Instant>,
    interval: Duration,
    writes: u64,
}

impl S0Bridge {
    /// Cria a ponte para `dest` (ou o caminho canônico).
    pub fn new(dest: Option<PathBuf>) -> Result<Self> {
        let dest = dest.unwrap_or_else(default_s0_path);
        let file = dest
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AetherError::Config("s0 bridge: caminho sem nome".into()))?;
        let tmp = unique_tmp(&dest, file);
        Ok(Self {
            dest,
            tmp,
            buf: [0u8; SNAPSHOT_BYTES],
            last_write: None,
            interval: STATE_INTERVAL,
            writes: 0,
        })
    }

    /// Caminho de destino.
    pub fn path(&self) -> &Path {
        &self.dest
    }

    /// Quantas escritas atômicas já foram feitas.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    /// Ajusta o intervalo de publicação (padrão 250 ms).
    pub fn set_interval(&mut self, interval: Duration) {
        self.interval = interval;
    }

    /// Grava se o intervalo decorreu. `Ok(true)` = arquivo publicado.
    pub fn maybe_write(&mut self, snapshot: &S0Snapshot) -> Result<bool> {
        let due = match self.last_write {
            None => true,
            Some(t) => t.elapsed() >= self.interval,
        };
        if !due {
            return Ok(false);
        }
        self.write_now(snapshot)?;
        Ok(true)
    }

    /// Grava imediatamente (buffer + `rename` atômico).
    pub fn write_now(&mut self, snapshot: &S0Snapshot) -> Result<()> {
        self.buf = snapshot.encode();
        let mut f = create_tmp(&self.tmp).map_err(AetherError::Io)?;
        f.write_all(&self.buf).map_err(AetherError::Io)?;
        f.sync_all().map_err(AetherError::Io)?;
        drop(f);
        rename_with_retry(&self.tmp, &self.dest).map_err(AetherError::Io)?;
        self.last_write = Some(Instant::now());
        self.writes += 1;
        Ok(())
    }

    /// Remove um temporário órfão de execução anterior.
    pub fn clean_stale_tmp(&self) {
        let _ = fs::remove_file(&self.tmp);
    }
}

// ---------------------------------------------------------------------------
// Auditoria 2026-11-30 — frame `AEAF` v2 (item 2 do plano)
//
// S0 (80 B) e GovernorState (32 B) eram publicados em DOIS arquivos com
// dois renames independentes. O v2 grava os dois num único arquivo de 112 B
// com um único `rename`: não existe mais janela em que o consumidor veja
// S0 de tick N+1 com o estado de N. O CRC individual de cada sub-frame é
// recalculado e os 4 bytes reservados do estado carregam o tick baixo,
// amarrando as duas metades. `aether_s0.bin`/`aether_state.bin` (v1)
// continuam sendo escritos para consumidores antigos.
// ---------------------------------------------------------------------------

pub const FRAME_V2_BYTES: usize = SNAPSHOT_BYTES + STATE_BYTES;
pub const FRAME_V2_MAGIC: &[u8; 4] = b"AEAF";
pub const FRAME_V2_TICK_OFFSET: usize = SNAPSHOT_BYTES + 24;

/// Caminho canônico do frame v2 (`<shared_dir>/aether_frame.bin`).
pub fn shared_frame_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_FRAME_PATH") {
        if !path.trim().is_empty() {
            return PathBuf::from(path.trim());
        }
    }
    shared_dir().join("aether_frame.bin")
}

#[derive(Debug)]
pub struct FrameV2Bridge {
    dest: PathBuf,
    tmp: PathBuf,
    buf: [u8; FRAME_V2_BYTES],
    enabled: bool,
    /// Intervalo de publicação em quadros (0 = todo quadro).
    interval: u64,
    /// Quadros vistos desde a criação (só a política adaptativa usa).
    frames: u64,
    /// Última assinatura de estado publicada (força escrita na transição).
    last_key: Option<(u8, u8, u16, u32, u8, bool)>,
}

impl FrameV2Bridge {
    pub fn new() -> Result<Self> {
        let dest = shared_frame_path();
        let file = dest
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AetherError::Config("frame v2: caminho sem nome".into()))?;
        let enabled = std::env::var("AETHER_FRAME_V2")
            .map(|v| v.trim() != "0")
            .unwrap_or(true);
        Ok(Self {
            tmp: unique_tmp(&dest, file),
            dest,
            buf: [0u8; FRAME_V2_BYTES],
            enabled,
            interval: 0,
            frames: 0,
            last_key: None,
        })
    }

    /// Intervalo de publicação em quadros (`0` = todo quadro).
    pub fn set_interval(&mut self, frames: u64) {
        self.interval = frames;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Codifica S0+estado num frame de 112 B com CRCs recalculados.
    pub fn encode(snapshot: &S0Snapshot, state: &GovernorState) -> [u8; FRAME_V2_BYTES] {
        let mut frame = [0u8; FRAME_V2_BYTES];
        let mut s0 = snapshot.encode();
        s0[0..4].copy_from_slice(FRAME_V2_MAGIC);
        let crc_s0 = crate::core::s0_snapshot::crc32_ieee(&s0[..SNAPSHOT_CRC_SPAN]);
        s0[SNAPSHOT_CRC_SPAN..SNAPSHOT_BYTES].copy_from_slice(&crc_s0.to_le_bytes());
        frame[..SNAPSHOT_BYTES].copy_from_slice(&s0);

        let mut st = state.encode();
        st[24..28].copy_from_slice(&(snapshot.tick as u32).to_le_bytes());
        let crc_st = crc32_ieee(&st[..STATE_CRC_SPAN]);
        st[STATE_CRC_SPAN..STATE_BYTES].copy_from_slice(&crc_st.to_le_bytes());
        frame[SNAPSHOT_BYTES..].copy_from_slice(&st);
        frame
    }

    /// Decodifica e exige que o tick da metade S0 case com o tick da metade
    /// de estado (anti-dessincronização entre campos).
    pub fn decode(raw: &[u8]) -> Option<(S0Snapshot, GovernorState)> {
        if raw.len() != FRAME_V2_BYTES || &raw[0..4] != FRAME_V2_MAGIC {
            return None;
        }
        let mut s0_raw = [0u8; SNAPSHOT_BYTES];
        s0_raw.copy_from_slice(&raw[..SNAPSHOT_BYTES]);
        // O CRC foi calculado sobre o corpo JÁ com o magic AEAF.
        let crc = crate::core::s0_snapshot::crc32_ieee(&s0_raw[..SNAPSHOT_CRC_SPAN]);
        if crc.to_le_bytes() != s0_raw[SNAPSHOT_CRC_SPAN..SNAPSHOT_BYTES] {
            return None;
        }
        // Só agora normalizamos para o decodificador v1 (que exige AES0) e
        // recalculamos o CRC do corpo normalizado.
        s0_raw[0..4].copy_from_slice(&SNAPSHOT_MAGIC);
        let crc = crate::core::s0_snapshot::crc32_ieee(&s0_raw[..SNAPSHOT_CRC_SPAN]);
        s0_raw[SNAPSHOT_CRC_SPAN..SNAPSHOT_BYTES].copy_from_slice(&crc.to_le_bytes());
        let s0 = S0Snapshot::decode(&s0_raw)?;

        let mut st_raw = [0u8; STATE_BYTES];
        st_raw.copy_from_slice(&raw[SNAPSHOT_BYTES..]);
        if u32::from_le_bytes(
            st_raw
                [FRAME_V2_TICK_OFFSET - SNAPSHOT_BYTES..FRAME_V2_TICK_OFFSET - SNAPSHOT_BYTES + 4]
                .try_into()
                .ok()?,
        ) != (s0.tick as u32)
        {
            return None;
        }
        let crc = crc32_ieee(&st_raw[..STATE_CRC_SPAN]);
        if crc.to_le_bytes() != st_raw[STATE_CRC_SPAN..STATE_BYTES] {
            return None;
        }
        let state = decode_state(&st_raw)?;
        Some((s0, state))
    }

    pub fn write_now(&mut self, s0: &S0Snapshot, state: &GovernorState) -> Result<()> {
        self.write_now_with(s0, state, true)
    }

    /// Grava o frame; `durable` controla o `fsync` do temporário.
    ///
    /// O `rename` continua por quadro (o leitor externo nunca vê quadro
    /// parcial). `durable = false` troca durabilidade sob queda de energia por
    /// latência: o frame v2 é propriocepção efêmera e o `S0Snapshot` de 80 B
    /// continua durável no seu próprio arquivo (250 ms). Em crash, o consumidor
    /// recalcula o v2 a partir do S0 + estado.
    pub fn write_now_with(
        &mut self,
        s0: &S0Snapshot,
        state: &GovernorState,
        durable: bool,
    ) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }
        self.buf = Self::encode(s0, state);
        let mut handle = create_tmp(&self.tmp).map_err(AetherError::Io)?;
        handle.write_all(&self.buf).map_err(AetherError::Io)?;
        if durable {
            handle.sync_all().map_err(AetherError::Io)?;
        }
        drop(handle);
        rename_with_retry(&self.tmp, &self.dest).map_err(AetherError::Io)?;
        Ok(())
    }

    /// Publica de forma adaptativa: sempre em transição de estado, senão
    /// respeitando `interval`. Devolve `true` se escreveu.
    ///
    /// A atomicidade de leitura é a mesma (`tmp` + `rename`); o que muda é a
    /// frequência com que o arquivo é substituído. Consumidores que exigem
    /// todo quadro devem usar `interval = 0` (tmpfs) ou ler o `S0Snapshot`.
    pub fn write_adaptive(
        &mut self,
        s0: &S0Snapshot,
        state: &GovernorState,
        violations: u64,
        durable: bool,
    ) -> Result<bool> {
        if !self.enabled {
            return Ok(false);
        }
        let key = (
            s0.flow_regime,
            s0.niche_role,
            s0.flags,
            s0.contradictions,
            state.niche_role,
            violations > 0,
        );
        let changed = self.last_key != Some(key);
        let due = adaptive_due(self.interval, self.frames, changed);
        self.frames = self.frames.wrapping_add(1);
        if !due {
            return Ok(false);
        }
        self.last_key = Some(key);
        self.write_now_with(s0, state, durable)?;
        Ok(true)
    }

    pub fn clean_stale_tmp(&self) {
        let _ = fs::remove_file(&self.tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> GovernorState {
        GovernorState {
            coherence_r: 0.87,
            identity_confidence: 0.93,
            free_energy: 0.041,
            flow_regime: 1,
            niche_role: 2,
            lan_peers: 3,
            cycle_us: 412,
            period_us: 10_004,
        }
    }

    #[test]
    fn crc32_ieee_vetor_conhecido() {
        // "123456789" ⇒ 0xCBF43926 (vetor canônico do CRC-32/ISO-HDLC).
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn fsync_amortizado_conta_um_em_cada_k() {
        let durables = (0..100u64).filter(|c| sync_due(*c, 25)).count();
        assert_eq!(durables, 4, "100 quadros com fsync a cada 25 = 4");
        assert!(sync_due(0, 0), "every=0 desliga a amortizacao");
        assert!(!sync_due(1, 25));
    }

    #[test]
    fn publicacao_adaptativa_respeita_intervalo_e_transicao() {
        // Intervalo 5: publica nos quadros 0 e 5, não no 1..4.
        assert!(adaptive_due(5, 0, false));
        assert!(!adaptive_due(5, 1, false));
        assert!(adaptive_due(5, 5, false));
        // Transição força publicação imediata.
        assert!(adaptive_due(5, 2, true));
        // tmpfs (intervalo 0) publica sempre.
        assert!(adaptive_due(0, 3, false));
    }

    #[test]
    fn frame_v2_roundtrip_e_amarracao_de_tick() {
        let s0 = S0Snapshot::at(7);
        let state = sample();
        let raw = FrameV2Bridge::encode(&s0, &state);
        assert_eq!(raw.len(), FRAME_V2_BYTES);
        assert_eq!(&raw[..4], FRAME_V2_MAGIC);
        let (decoded_s0, decoded_state) = FrameV2Bridge::decode(&raw).unwrap();
        assert_eq!(decoded_s0.tick, 7);
        assert_eq!(decoded_state.cycle_us, state.cycle_us);

        // tick da metade de estado divergente do S0 => frame recusado.
        let mut bad = raw;
        bad[FRAME_V2_TICK_OFFSET] ^= 1;
        assert!(FrameV2Bridge::decode(&bad).is_none());
    }

    #[test]
    fn frame_32b_roundtrip_e_deteccao_de_corrupcao() {
        let st = sample();
        let buf = st.encode();
        assert_eq!(buf.len(), STATE_BYTES);
        assert_eq!(decode_state(&buf), Some(st));
        assert_eq!(st.period_us, 10_004, "periodo publicado no frame");
        assert_eq!(&buf[24..28], &[0u8; 4], "reservado deve ficar zerado");

        let mut bad = buf;
        bad[3] ^= 0x40;
        assert_eq!(decode_state(&bad), None, "CRC deve rejeitar corrupcao");
        assert_eq!(decode_state(&buf[..31]), None, "tamanho errado");
    }

    #[test]
    fn ponte_grava_atomicamente_e_respeita_intervalo() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("aether_state_unit_{}.bin", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut bridge = StateBridge::new(Some(path.clone())).expect("bridge");
        // Intervalo longo: garante que a 1ª gravação acontece e a 2ª não.
        bridge.set_interval(Duration::from_secs(3600));
        assert!(bridge.maybe_write(&sample()).expect("write"));
        assert_eq!(read_state_file(&path).expect("read"), sample());
        assert!(
            !bridge.maybe_write(&sample()).expect("skip"),
            "nao deveria gravar antes do intervalo"
        );
        // Intervalo curto: a 3ª gravação acontece.
        bridge.set_interval(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(10));
        assert!(bridge.maybe_write(&sample()).expect("write 2"));
        assert_eq!(bridge.writes(), 2);
        let _ = fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn read_shared_rejeita_symlink() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("aether_shared_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.bin");
        fs::write(&real, [0u8; 32]).unwrap();
        assert!(read_shared(&real).is_ok());
        let link = dir.join("link.bin");
        symlink(&real, &link).unwrap();
        assert!(read_shared(&link).is_err(), "symlink não é contrato");
        let _ = fs::remove_dir_all(&dir);
    }

    fn s0() -> S0Snapshot {
        let mut s = S0Snapshot::at(7);
        s.r_order = 0.87;
        s.free_energy = 0.041;
        s.self_field_err = 0.12;
        s.contradictions = 2;
        s.flow_regime = 1;
        s.cert_digest = [9u8; 32];
        s
    }

    #[test]
    fn s0_bridge_grava_e_le_contrato_80b() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("aether_s0_unit_{}.bin", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut bridge = S0Bridge::new(Some(path.clone())).expect("s0 bridge");
        bridge.set_interval(Duration::from_secs(3600));
        assert!(bridge.maybe_write(&s0()).expect("write"));
        assert_eq!(read_s0_file(&path).expect("read"), s0());
        // Tick antigo não é rejeitado na leitura — reconcile é decisão do
        // consumidor (sem LWW na escrita atômica).
        assert!(!bridge.maybe_write(&s0()).expect("skip"), "intervalo");
        bridge.set_interval(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(10));
        assert!(bridge.maybe_write(&s0()).expect("write 2"));
        assert_eq!(bridge.writes(), 2);
        let mut corrompido = path.clone();
        let _ = fs::write(&corrompido, [0u8; 79]);
        corrompido = path;
        assert!(read_s0_file(&corrompido).is_err(), "CRC deve rejeitar");
        let _ = fs::remove_file(&corrompido);
    }
}

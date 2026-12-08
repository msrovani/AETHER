#!/usr/bin/env python3
"""GPU-HV v0: varredura Hamming exata do HvBank na GPU, com verdade em CPU.

Lê `hv/bank.bin` (AETHV1), usa os próprios átomos (com 10% dos bytes corrompidos)
como consultas e mede:
* correção: conjunto top-k igual ao da CPU (desempate por índice);
* latência p50/p99 por consulta;
* pico de VRAM.

Uso:
  target/py-cuda/Scripts/python.exe tools/gpu_hv_probe.py --queries 200 --verify 5
  target/py-cuda/Scripts/python.exe tools/gpu_hv_probe.py --bank <...> --queries 20
"""
from __future__ import annotations

import argparse
import struct
import time
from pathlib import Path

import numpy as np
import torch


def load_bank(path: Path) -> tuple[np.ndarray, int, int]:
    raw = path.read_bytes()
    count = struct.unpack_from("<Q", raw, 28)[0]
    words = struct.unpack_from("<I", raw, 16)[0]
    payload = np.frombuffer(raw, dtype=np.uint8, offset=128)
    return payload.reshape(count, words * 8).copy(), count, words


def popcount_bytes(x: torch.Tensor) -> torch.Tensor:
    """Popcount por byte com máscaras (sem tabela nem cast para int64)."""
    x = x - ((x >> 1) & 0x55)
    x = (x & 0x33) + ((x >> 2) & 0x33)
    x = (x + (x >> 4)) & 0x0F
    return x


def gpu_distances(bank: torch.Tensor, q: torch.Tensor, chunk: int) -> torch.Tensor:
    n = bank.shape[0]
    out = torch.empty(n, dtype=torch.int32, device=bank.device)
    for start in range(0, n, chunk):
        end = min(start + chunk, n)
        x = torch.bitwise_xor(bank[start:end], q)
        out[start:end] = popcount_bytes(x).sum(dim=1, dtype=torch.int32)
    return out


def cpu_distances(
    bank: np.ndarray, q: np.ndarray, table: np.ndarray, chunk: int
) -> np.ndarray:
    n = bank.shape[0]
    out = np.empty(n, dtype=np.int32)
    for start in range(0, n, chunk):
        end = min(start + chunk, n)
        x = np.bitwise_xor(bank[start:end], q)
        out[start:end] = table[x].sum(axis=1, dtype=np.int32)
    return out


def topk(dist: np.ndarray, k: int) -> np.ndarray:
    idx = np.arange(dist.shape[0])
    return np.lexsort((idx, dist))[:k]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bank", type=Path, default=Path("target/b2_100k/hv/bank.bin"))
    ap.add_argument("--queries", type=int, default=200)
    ap.add_argument("--verify", type=int, default=5)
    ap.add_argument("--chunk", type=int, default=16384)
    ap.add_argument("--k", type=int, default=10)
    ap.add_argument("--out", type=Path, default=Path("target/aether_gpu_hv.json"))
    args = ap.parse_args()

    bank_np, count, words = load_bank(args.bank)
    bytes_per_atom = words * 8
    print(f"banco: {args.bank} · {count} átomos · {bytes_per_atom * 8} bits")
    bank = torch.from_numpy(bank_np).to("cuda")
    torch.cuda.reset_peak_memory_stats()

    table = np.array([bin(i).count("1") for i in range(256)], dtype=np.uint8)
    # Consultas determinísticas: átomo i com 10% dos bytes invertidos.
    rng = np.random.default_rng(0xA37E)
    qs = []
    for i in range(args.queries):
        q = bank_np[i % count].copy()
        idx = rng.choice(bytes_per_atom, size=max(1, bytes_per_atom // 10), replace=False)
        q[idx] ^= 0xFF
        qs.append(q)

    # aquecimento
    _ = gpu_distances(bank, torch.from_numpy(qs[0]).to("cuda"), args.chunk)

    us = []
    mismatches = 0
    for i, q_np in enumerate(qs):
        q = torch.from_numpy(q_np).to("cuda")
        t0 = time.perf_counter()
        dist = gpu_distances(bank, q, args.chunk)
        got = topk(dist.cpu().numpy(), args.k)
        us.append((time.perf_counter() - t0) * 1e6)
        if i < args.verify:
            want = topk(cpu_distances(bank_np, q_np, table, args.chunk), args.k)
            if not np.array_equal(got, want):
                mismatches += 1
    us.sort()
    p50 = us[len(us) // 2]
    p99 = us[min(len(us) * 99 // 100, len(us) - 1)]
    peak = torch.cuda.max_memory_allocated() / 2**20
    print(
        f"consultas={len(qs)} k={args.k} p50={p50:.1f}us p99={p99:.1f}us "
        f"vram_pico={peak:.0f}MB verif={args.verify} divergencias={mismatches}"
    )
    ok = mismatches == 0
    print("veredito:", "GO (correção)" if ok else "NO-GO (divergência)")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(
        (
            "{\n"
            f'  "bank_atoms": {count},\n'
            f'  "queries": {len(qs)},\n'
            f'  "k": {args.k},\n'
            f'  "p50_us": {p50:.2f},\n'
            f'  "p99_us": {p99:.2f},\n'
            f'  "vram_peak_mb": {peak:.0f},\n'
            f'  "verified": {args.verify},\n'
            f'  "mismatches": {mismatches},\n'
            f'  "go_correctness": {str(ok).lower()}\n'
            "}\n"
        ),
        encoding="utf-8",
    )
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())

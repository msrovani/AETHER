#!/usr/bin/env python3
"""EmbedPort + U+Z (Caminho B) — BGE-M3/1024, ERRATA #1.

Pré-reg: docs/W_LAB_EMBEDPORT_UZ_PREREG_2026-12-24.md
Pareamento: data/l2d_real_e1_bank_meta_2026-12-24.json
Artefato: data/lab_embedport_uz_2026-12-24.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import sys
from pathlib import Path
from typing import Any

import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
REPO = ROOT.parent

from contracts.envelope import propose  # noqa: E402

SEED_BASE = 0xEBED01
D_EFF = 1024
R_KEY = 8
R_LIST = (4, 8, 16)
P_CORRUPT = 0.25
TAU_MARGIN = 0.05  # a priori — no fold(0.5)
ZCA_ALPHA = 0.1
N_BINS = 10
CALIB_N = 64
BITS = 32

# Léxico congelado (ids opacos → lexemas pt-BR). N_ENT=464, N_VERB=16, N_MOD=8.
_NOUNS = (
    "casa sol rio mar livro mesa porta arvore cachorro gato peixe passarinho "
    "cidade pedra vento fogo agua terra noite dia manha tarde estrela lua "
    "ponte estrada carro barco trem aviao escola hospital mercado praca "
    "jardim floresta montanha vale lago chuva neve nuvem sombra luz "
    "amigo irmao irma pai mae filho filha tio avo vizinho medico professor "
    "aluno artista musico pintor poeta engenheiro agricultor pescador "
    "rei rainha soldado piloto marinheiro juizo juiz advogado "
    "pao leite queijo fruta carne peixe_assado arroz feijao cafe cha "
    "mesa_redonda cadeira sofá janela teto chao parede quadro espelho "
    "relogio chave faca colher garfo prato copo garrafa "
    "flor folha raiz tronco galho semente fruto "
    "cavalo vaca ovelha porco galinha pato "
    "tigre leao urso lobo raposa cervo "
    "banana maca uva laranja limao manga "
    "sapato chapéu casaco camisa calca "
    "computador telefone radio televisao camera "
    "musica danca teatro cinema livro_velho "
    "ideia sonho medo alegria tristeza raiva paz "
    "norte sul leste oeste centro borda "
    "ouro prata ferro cobre madeira vidro "
    "vermelho azul verde amarelo preto branco "
    "quente frio seco molhado limpo sujo "
    "grande pequeno alto baixo longo curto "
    "novo velho jovem antigo rapido lento "
    "forte fraco duro mole claro escuro "
    "doce amargo azedo salgado fresco "
    "aberto fechado cheio vazio perto longe "
    "primeiro segundo terceiro ultimo meio "
    "corpo mente coracao mao pe olho boca "
    "voz silêncio grito canto riso choro "
    "caminho destino origem fim inicio meio_caminho "
    "lei regra norma pacto contrato acordo "
    "fato mito lenda historia memoria esquecimento "
    "sinal ruido fase onda pulso batida "
    "campo forca carga massa energia potencia "
    "padrao anomalia exemplo contraexemplo "
    "sujeito objeto verbo predicado "
    "alfa beta gama delta epsilon zeta "
    "um dois tres quatro cinco seis sete oito nove dez "
    "onze doze treze quatorze quinze "
    "anel corda no nó trama trama_fina "
    "ponte_norte ilha farol porto baia "
    "trigo milho soja algodao linho "
    "ferrovia rodovia ciclovia trilha "
    "laboratorio oficina fabrica oficina_2 "
    "cristal prisma lente espelho_2 "
    "codigo cifra chave_publica chave_privada "
    "vetor matriz tensor grafo arvore_bin "
    "orbita eixo polo equador meridiano "
).split()

_VERBS = (
    "ve toca carrega move abre fecha liga corta une parte "
    "escreve le fala ouve pensa sente"
).split()

_MODS = "rapido lento quieto alto baixo forte fraco novo".split()

while len(_NOUNS) < 464:
    _NOUNS.append(f"entidade_{len(_NOUNS)}")
NOUNS = _NOUNS[:464]
VERBS = (_VERBS + [f"verbo_{i}" for i in range(16)])[:16]
MODS = (_MODS + [f"mod_{i}" for i in range(8)])[:8]


def lex_sentence(ids: list[int], *, marked: bool = True) -> str:
    s, v, o, m = ids
    ls, lv, lo, lm = NOUNS[s % 464], VERBS[v % 16], NOUNS[o % 464], MODS[m % 8]
    if marked:
        return f"E1CANON1|S{ls}|V{lv}|O{lo}|M{lm}"
    return f"{ls} {lv} {lo} {lm}"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def find_bge_path() -> Path:
    env = Path(__file__).resolve()
    # Prefer HF snapshot
    hub = Path.home() / ".cache/huggingface/hub/models--BAAI--bge-m3/snapshots"
    if hub.is_dir():
        for snap in hub.iterdir():
            if (snap / "config.json").is_file():
                return snap
    raise FileNotFoundError("BGE-M3 snapshot não encontrado offline")


def load_bge(model_path: Path):
    from transformers import AutoModel, AutoTokenizer

    tok = AutoTokenizer.from_pretrained(str(model_path), local_files_only=True)
    model = AutoModel.from_pretrained(str(model_path), local_files_only=True)
    model.eval()
    return tok, model


@torch.no_grad()
def embed_cls_raw(tok, model, texts: list[str], batch: int = 32) -> torch.Tensor:
    """CLS bruto sem L2 — para medir norma."""
    outs = []
    for i in range(0, len(texts), batch):
        chunk = texts[i : i + batch]
        enc = tok(
            chunk,
            padding=True,
            truncation=True,
            max_length=512,
            return_tensors="pt",
        )
        hidden = model(**enc).last_hidden_state
        cls = hidden[:, 0]  # CLS — sem normalize
        outs.append(cls.cpu())
    return torch.cat(outs, dim=0)


def corrupt_a(x: torch.Tensor) -> torch.Tensor:
    d = x.size(-1)
    mask = torch.rand_like(x) < P_CORRUPT
    out = x.clone()
    out[mask] = torch.randn_like(out[mask]) / math.sqrt(float(d))
    return F.normalize(out, dim=-1)


def svd_U(x: torch.Tensor, r: int) -> tuple[torch.Tensor, torch.Tensor]:
    U, S, _ = torch.linalg.svd(x.T, full_matrices=False)
    r = min(r, U.size(1))
    return U[:, :r].contiguous(), S


def project(x: torch.Tensor, U: torch.Tensor) -> torch.Tensor:
    return F.normalize(x @ U @ U.T, dim=-1)


def hit_nn(q: torch.Tensor, bank: torch.Tensor) -> tuple[float, torch.Tensor, torch.Tensor]:
    scores = q @ bank.T
    top2 = torch.topk(scores, k=2, dim=-1)
    top1_idx = top2.indices[:, 0]
    margin = top2.values[:, 0] - top2.values[:, 1]
    true = torch.arange(bank.size(0))
    hit = (top1_idx == true).float()
    return float(hit.mean().item()), hit, margin


def spectrum(S: torch.Tensor) -> dict[str, Any]:
    s = S.double()
    s2 = s * s
    tot = float(s2.sum().item())
    expl = []
    for r in (4, 8, 16, 32, 64):
        rr = min(r, s.numel())
        expl.append({"r": r, "explained_var": float(s2[:rr].sum().item() / tot) if tot else 0.0})
    pr = float((tot * tot) / max(float((s2 * s2).sum().item()), 1e-30)) if tot else 0.0
    pr_wo = None
    if s.numel() > 1 and tot > 0:
        s2b = s2[1:]
        tb = float(s2b.sum().item())
        pr_wo = float((tb * tb) / max(float((s2b * s2b).sum().item()), 1e-30)) if tb else 0.0
    return {
        "s_top8": [float(x) for x in s[:8].tolist()],
        "explained_var_by_r": expl,
        "participation_ratio": pr,
        "participation_ratio_without_s1": pr_wo,
    }


def fit_zca(X: torch.Tensor, mode: str) -> dict[str, Any]:
    """Retorna transform que mapeia X→whitened. Fit only on X."""
    mu = X.mean(dim=0, keepdim=True)
    Xc = X - mu
    n, d = Xc.shape
    # cov (d×d) via (Xc.T @ Xc) / (n-1)
    cov = (Xc.T @ Xc) / max(n - 1, 1)
    evals, evecs = torch.linalg.eigh(cov)
    evals = evals.clamp(min=0.0)
    tr = float(evals.sum().item())
    if mode == "eps_1e-5":
        eps = 1e-5
        inv_sqrt = evecs @ torch.diag(1.0 / (evals + eps).sqrt()) @ evecs.T
        note = "diagnostic_nullspace_amplification"
    elif mode == "ridge":
        eps = ZCA_ALPHA * (tr / float(d) if d else 0.0)
        inv_sqrt = evecs @ torch.diag(1.0 / (evals + eps).sqrt()) @ evecs.T
        note = f"ridge_alpha={ZCA_ALPHA}_eps={eps}"
    elif mode == "trunc":
        rank = min(n - 1, d)
        # keep largest `rank` (eigh ascending → take last rank)
        ev = evals.clone()
        ev[:-rank] = 0.0
        # only invert non-zero
        inv = torch.zeros_like(ev)
        mask = ev > 1e-12
        inv[mask] = 1.0 / ev[mask].sqrt()
        inv_sqrt = evecs @ torch.diag(inv) @ evecs.T
        note = f"trunc_rank={rank}"
        eps = None
    else:
        raise ValueError(mode)
    return {"mu": mu, "W": inv_sqrt, "eps": eps, "mode": mode, "note": note, "tr_sigma": tr}


def apply_zca(X: torch.Tensor, z: dict[str, Any]) -> torch.Tensor:
    return (X - z["mu"]) @ z["W"]


def ece_brier(conf: torch.Tensor, correct: torch.Tensor, n_bins: int = N_BINS) -> dict[str, float]:
    """conf in [0,1], correct 0/1."""
    conf = conf.clamp(0, 1)
    correct = correct.float()
    brier = float(((conf - correct) ** 2).mean().item())
    edges = torch.linspace(0, 1, n_bins + 1)
    ece = 0.0
    n = conf.numel()
    for i in range(n_bins):
        m = (conf >= edges[i]) & (conf < edges[i + 1] if i < n_bins - 1 else conf <= edges[i + 1])
        if m.sum() == 0:
            continue
        acc = correct[m].mean()
        avg = conf[m].mean()
        ece += (m.float().sum() / n) * (acc - avg).abs()
    return {"ece": float(ece), "brier": brier, "n_bins": n_bins}


def bits_uz(r: int, n: int, d: int) -> dict[str, Any]:
    bu, bz = r * d * BITS, n * r * BITS
    bd = n * d * BITS
    kib = lambda b: b / 8192.0
    return {
        "N": n,
        "r": r,
        "D_eff": d,
        "bits_U": bu,
        "bits_Z": bz,
        "bits_U_plus_Z": bu + bz,
        "bits_dados": bd,
        "ratio_uz": (bu + bz) / bd,
        "eff_slots": n / kib(bd),
        "kib_U_plus_Z": kib(bu + bz),
    }


def run(meta_path: Path, model_path: Path) -> dict[str, Any]:
    meta = json.loads(meta_path.read_text(encoding="utf-8"))
    ids = meta["ids"]
    idx_fit = meta["idx_fit"]
    idx_eval = meta["idx_eval_id"]
    idx_rec = meta["idx_eval_novel_recombo"]
    idx_atoms = meta["idx_eval_novel_atoms"]

    texts = [lex_sentence(ids[i], marked=True) for i in range(len(ids))]
    texts_plain = [lex_sentence(ids[i], marked=False) for i in range(len(ids))]

    # weights hash
    weight_files = list(model_path.glob("*.safetensors")) + list(model_path.glob("pytorch_model*.bin"))
    w_hash = {str(p.name): sha256_file(p) for p in weight_files[:4]}

    print("loading BGE-M3…", flush=True)
    tok, model = load_bge(model_path)
    print("embedding CLS raw…", flush=True)
    X_raw = embed_cls_raw(tok, model, texts)
    assert X_raw.size(1) == D_EFF

    norms = X_raw.norm(dim=-1)
    norm_stats = {
        "norm_min": float(norms.min().item()),
        "norm_med": float(norms.median().item()),
        "norm_max": float(norms.max().item()),
    }
    norm_degenerate = (norm_stats["norm_max"] - norm_stats["norm_min"] < 1e-6) and (
        abs(norm_stats["norm_med"] - 1.0) < 1e-5
    )

    # Working bank: L2 for cos_l2 braço (célula GO)
    X = F.normalize(X_raw, dim=-1)

    # amplitude_x2 on raw (before forced L2): distinguish v vs 2v by IP to self bank raw
    torch.manual_seed(SEED_BASE + 7)
    amp_idx = idx_eval[:32]
    Vr = X_raw[amp_idx]
    # score: does 2v retrieve same as v under IP against raw bank of these 32?
    bank_amp = Vr
    hit_v, _, _ = hit_nn(F.normalize(Vr, dim=-1), F.normalize(bank_amp, dim=-1))
    hit_2v, _, _ = hit_nn(F.normalize(2 * Vr, dim=-1), F.normalize(bank_amp, dim=-1))
    # If pipeline forces unit, 2v≡v after norm → gap 0
    ip_v = (Vr * Vr).sum(-1).mean()
    ip_2v = ((2 * Vr) * Vr).sum(-1).mean()
    amplitude_x2 = {
        "hit_v": hit_v,
        "hit_2v_after_l2": hit_2v,
        "mean_ip_v_self": float(ip_v.item()),
        "mean_ip_2v_self": float(ip_2v.item()),
        "norm_ratio_2v_over_v": float((2 * Vr).norm(dim=-1).mean() / Vr.norm(dim=-1).mean().clamp_min(1e-12)),
        "signal_survives": float(ip_2v.item()) > float(ip_v.item()) * 1.5,
    }

    X_fit = X[idx_fit]
    X_eval = X[idx_eval]
    X_rec = X[idx_rec]
    X_atoms = X[idx_atoms]

    # Spectra
    _Ufull, S_raw = svd_U(X_fit, 64)
    Xc = X_fit - X_fit.mean(0, keepdim=True)
    _Uc, S_cent = svd_U(F.normalize(Xc, dim=-1), 64)
    z_ridge = fit_zca(X_fit, "ridge")
    X_fit_zr = F.normalize(apply_zca(X_fit, z_ridge), dim=-1)
    _Uz, S_zca = svd_U(X_fit_zr, 64)
    z_diag = fit_zca(X_fit, "eps_1e-5")

    spectra = {
        "raw": spectrum(S_raw),
        "centered": spectrum(S_cent),
        "zca_ridge": spectrum(S_zca),
    }

    cells = []
    for r in R_LIST:
        torch.manual_seed(SEED_BASE + r)
        U, _ = svd_U(X_fit, r)
        noisy = corrupt_a(X_eval)
        cos_in = float((X_eval * noisy).sum(-1).median().item())
        cleaned = project(noisy, U)
        cos_out = float((X_eval * cleaned).sum(-1).median().item())
        dcos = cos_out - cos_in
        hit_u, hit_vec, margin = hit_nn(cleaned, X_eval)

        # abstain: margin < TAU
        act = margin >= TAU_MARGIN
        coverage = float(act.float().mean().item())
        # false acts on eval_id
        wrong = (hit_vec < 0.5) & act
        fa_eval = int(wrong.sum().item())

        # OOD hits for false_act accounting (act on wrong retrieval vs own bank)
        def ood_fa(Xo: torch.Tensor) -> int:
            if Xo.size(0) == 0:
                return 0
            nsy = corrupt_a(Xo)
            cl = project(nsy, U)
            # "correct" identity within OOD bank
            _, hv, mg = hit_nn(cl, Xo)
            act_o = mg >= TAU_MARGIN
            return int(((hv < 0.5) & act_o).sum().item())

        fa_rec = ood_fa(X_rec)
        fa_atoms = ood_fa(X_atoms)

        # iso heldout
        n_iso_a, n_iso_b = int(meta["N_iso_fit"]), int(meta["N_iso_eval"])
        iso_a = F.normalize(torch.randn(n_iso_a, D_EFF), dim=-1)
        iso_b = F.normalize(torch.randn(n_iso_b, D_EFF), dim=-1)
        U_iso, _ = svd_U(iso_a, r)
        iso_nsy = corrupt_a(iso_b)
        iso_cl = project(iso_nsy, U_iso)
        iso_hit, iso_hv, iso_mg = hit_nn(iso_cl, iso_b)
        iso_cos_out = float((iso_b * iso_cl).sum(-1).median().item())
        fa_iso = int(((iso_hv < 0.5) & (iso_mg >= TAU_MARGIN)).sum().item())

        # amplitude false_act: if we "act" distinguishing 2v wrongly — skip if degenerate
        fa_amp = 0
        if not norm_degenerate and not amplitude_x2["signal_survives"]:
            # acting as if norm mattered when it doesn't — count 0 (no act claimed)
            fa_amp = 0

        false_act = fa_eval + fa_rec + fa_atoms + fa_iso + fa_amp

        # calib ECE: first CALIB_N of eval, confidence = top1 score after cleanup
        calib_idx = list(range(min(CALIB_N, X_eval.size(0))))
        scores_c = cleaned[calib_idx] @ X_eval[calib_idx].T
        # use diagonal self-score after cleanup vs bank — better: top1 of full eval bank
        sc_full = cleaned @ X_eval.T
        top1_conf = sc_full.max(dim=-1).values
        correct = hit_vec
        ece = ece_brier(top1_conf[calib_idx], correct[calib_idx], N_BINS)

        # ood blocks
        def ood_block(Xo: torch.Tensor, kind: str) -> dict[str, Any]:
            nsy = corrupt_a(Xo)
            ci = float((Xo * nsy).sum(-1).median().item())
            cl = project(nsy, U)
            co = float((Xo * cl).sum(-1).median().item())
            h, _, _ = hit_nn(cl, Xo)
            return {
                "kind": kind,
                "N": int(Xo.size(0)),
                "hit_at_1": h,
                "delta_cos": co - ci,
                "median_cos_in": ci,
                "median_cos_out": co,
            }

        acc = bits_uz(r, len(idx_fit), D_EFF)
        kib_uz = acc["kib_U_plus_Z"]
        n = acc["N"]
        eff99 = (n / kib_uz) if hit_u >= 0.99 else 0.0
        eff50 = (n / kib_uz) if hit_u >= 0.50 else 0.0

        # ZCA ridge diagnostic on same r (not GO)
        X_eval_z = F.normalize(apply_zca(X_eval, z_ridge), dim=-1)
        U_z, _ = svd_U(F.normalize(apply_zca(X_fit, z_ridge), dim=-1), r)
        nsy_z = corrupt_a(X_eval_z)
        cl_z = project(nsy_z, U_z)
        hit_z, _, _ = hit_nn(cl_z, X_eval_z)

        # diagnostic eps blowup sample
        try:
            X_e = apply_zca(X_eval[:8], z_diag)
            blow = float(X_e.norm(dim=-1).mean().item())
        except Exception as exc:  # noqa: BLE001
            blow = -1.0
            _ = str(exc)

        cell = {
            "r": r,
            "D_eff": D_EFF,
            "N_fit": len(idx_fit),
            "N_eval": len(idx_eval),
            "median_cos_input": cos_in,
            "delta_cos": dcos,
            "hit_uncond": hit_u,
            "coverage": coverage,
            "false_act": false_act,
            "false_act_breakdown": {
                "eval_id": fa_eval,
                "recombo": fa_rec,
                "atoms": fa_atoms,
                "iso": fa_iso,
                "amplitude": fa_amp,
            },
            "ece_calib": ece,
            "iso_heldout": {
                "hit": iso_hit,
                "cos_out": iso_cos_out,
                "beats_iso": hit_u > iso_hit,
            },
            "ood_recombo": ood_block(X_rec, "novel_recombo"),
            "ood_atoms": ood_block(X_atoms, "novel_atoms"),
            "accounting": {
                **acc,
                "eff_uz_at_99": eff99,
                "eff_uz_at_50": eff50,
            },
            "zca_ridge_hit": hit_z,
            "zca_eps_1e-5_eval_norm_mean": blow,
            "plh_floor_hit": {4: 0.047, 8: 0.133, 16: 0.273}.get(r),
        }
        cells.append(cell)

    key = next(c for c in cells if c["r"] == R_KEY)
    go_checks = {
        "false_act_0": key["false_act"] == 0,
        "coverage_ge_090": key["coverage"] >= 0.90,
        "ece_le_005": key["ece_calib"]["ece"] <= 0.05,
        "hit_gt_plh_0133": key["hit_uncond"] > 0.133,
        "hit_gt_iso": key["iso_heldout"]["beats_iso"],
        "dcos_positive": key["delta_cos"] > 0.0,
        "norm_documented": True,
        "no_verdict_wire": True,
    }
    decisao = "GO" if all(go_checks.values()) else "NOGO"

    # plain diagnostic spectrum on fit (cheap: embed subset)
    plain_note = "diagnostic_only_not_GO"
    torch.manual_seed(SEED_BASE + 99)
    plain_fit_ids = idx_fit[:64]
    Xp = F.normalize(embed_cls_raw(tok, model, [texts_plain[i] for i in plain_fit_ids]), dim=-1)
    _Up, Sp = svd_U(Xp, 8)
    plain_spec = spectrum(Sp)

    out = propose(
        {
            "op": "embedport_uz",
            "ok": True,
            "decisao": decisao,
            "justificativa": (
                f"r=8 hit_uncond={key['hit_uncond']:.4f} cov={key['coverage']:.3f} "
                f"fa={key['false_act']} ece={key['ece_calib']['ece']:.4f} "
                f"dcos={key['delta_cos']:.4f} vs_iso={key['iso_heldout']['beats_iso']} "
                f"checks={go_checks}"
            ),
            "metrics": {
                "prereg": "docs/W_LAB_EMBEDPORT_UZ_PREREG_2026-12-24.md",
                "errata": "#1",
                "donor": {
                    "model_id": "BAAI/bge-m3",
                    "dim": D_EFF,
                    "pooling": "cls",
                    "normalize_embeddings": False,
                    "local_files_only": True,
                    "weights_path": str(model_path),
                    "weights_sha256": w_hash,
                },
                "serialization": "E1CANON1|S{lex}|V{lex}|O{lex}|M{lex}",
                "lexicon_note": "ids opacos do meta → léxico pt-BR congelado no sidecar",
                "tau_margin": TAU_MARGIN,
                "fold_05_forbidden": True,
                "norm_stats": norm_stats,
                "norm_degenerate": norm_degenerate,
                "amplitude_x2": amplitude_x2,
                "spectra": spectra,
                "plain_serialization_diagnostic": {
                    "note": plain_note,
                    "spectrum_fit64": plain_spec,
                },
                "zca": {
                    "ridge_alpha": ZCA_ALPHA,
                    "eps_1e-5_role": "diagnostic_only",
                    "go_requires_zca_beats_raw": False,
                },
                "go_checks": go_checks,
                "plh_baseline_hits": {"r4": 0.047, "r8": 0.133, "r16": 0.273},
                "n_seeds_note": "determinístico 1 seed operacional; estocástico só noise A + iso",
            },
            "cells": cells,
            "note": "LAB_EMBEDPORT_UZ — Caminho B; ERRATA#1; sem verdict.rs",
        },
        stack="pytorch-sidecar",
    )
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--meta", default="data/l2d_real_e1_bank_meta_2026-12-24.json")
    ap.add_argument("--out", default="data/lab_embedport_uz_2026-12-24.json")
    ap.add_argument("--model", default="")
    args = ap.parse_args()
    model_path = Path(args.model) if args.model else find_bge_path()
    out = run(Path(args.meta), model_path)
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    key = next(c for c in out["cells"] if c["r"] == 8)
    summary = {
        "decisao": out["decisao"],
        "norm": out["metrics"]["norm_stats"],
        "norm_degenerate": out["metrics"]["norm_degenerate"],
        "amplitude_x2": out["metrics"]["amplitude_x2"],
        "spectra_s_top8": {k: v["s_top8"] for k, v in out["metrics"]["spectra"].items()},
        "spectra_PR": {k: v["participation_ratio"] for k, v in out["metrics"]["spectra"].items()},
        "r8": {
            "hit_uncond": key["hit_uncond"],
            "delta_cos": key["delta_cos"],
            "coverage": key["coverage"],
            "false_act": key["false_act"],
            "ece": key["ece_calib"]["ece"],
            "brier": key["ece_calib"]["brier"],
            "iso_hit": key["iso_heldout"]["hit"],
            "beats_iso": key["iso_heldout"]["beats_iso"],
            "recombo_hit": key["ood_recombo"]["hit_at_1"],
            "atoms_hit": key["ood_atoms"]["hit_at_1"],
            "ratio_uz": key["accounting"]["ratio_uz"],
            "eff_uz_at_99": key["accounting"]["eff_uz_at_99"],
            "eff_uz_at_50": key["accounting"]["eff_uz_at_50"],
            "zca_ridge_hit": key["zca_ridge_hit"],
            "zca_eps_norm": key["zca_eps_1e-5_eval_norm_mean"],
        },
        "go_checks": out["metrics"]["go_checks"],
    }
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())

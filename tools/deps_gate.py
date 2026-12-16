#!/usr/bin/env python3
"""Gate de dependências do AETHER (docs/DEPENDENCY_POLICY.md).

Valida:
- dependências diretas de `Cargo.toml` contra `data/dependency_allowlist.json`;
- buckets de feature (capacidade vazia não pode habilitar crate; cada crate só
  é habilitado por features do seu bucket);
- `Cargo.lock` completo: membros do workspace, dependências diretas resolvidas,
  origem (somente crates.io ou path de workspace), checksum e versões;
- advisories conhecidos (RustSec relevante para esta linha) sobre TODO o lock;
- entradas obsoletas na allowlist (`stale_allowlist`) também falham o gate.

Uso: python tools/deps_gate.py
"""
from __future__ import annotations

import json
import sys
import tomllib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent

# Features que habilitam dependências opcionais e os buckets permitidos para
# cada uma. Buckets vazios (embed/mmap/sandbox) não podem habilitar nada.
FEATURE_BUCKETS: dict[str, set[str]] = {
    "m4": {"platform"},
    "clip": {"platform"},
    "affinity": {"platform"},
    "gpu": {"platform"},
    "api": {"agent"},
    "agent": {"agent"},
    "dashboard": {"dashboard", "agent"},
    "jit": {"jit"},
    "crypto": {"crypto"},
    "embed": {"embed"},
    "mmap": {"mmap"},
    "sandbox": {"sandbox"},
}

# (id, crate, introduzido_inclusive | None, corrigido_exclusive)
ADVISORIES: list[tuple[str, str, str | None, str]] = [
    # serde_json: stack overflow/RawValue/bool keys corrigidos em 1.0.157.
    ("RUSTSEC-2026-0650", "serde_json", "1.0.29", "1.0.157"),
    ("RUSTSEC-2026-0649", "serde_json", "1.0.131", "1.0.157"),
    ("RUSTSEC-2026-0659", "serde_json", "1.0.105", "1.0.156"),
    # crossbeam-channel: double-free corrigido em 0.5.15.
    ("RUSTSEC-2025-0024", "crossbeam-channel", "0.5.12", "0.5.15"),
    # rand: custom logger unsound corrigido em 0.8.6.
    ("RUSTSEC-2026-0097", "rand", "0.8.0", "0.8.6"),
    # cranelift-codegen: codegen x64 corrigido em 0.73.1.
    ("RUSTSEC-2021-0067", "cranelift-codegen", None, "0.73.1"),
]

ALLOWED_REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def parse_version(text: str) -> tuple[int, int, int] | None:
    core = text.split("+", 1)[0].split("-", 1)[0]
    parts = core.split(".")
    if len(parts) != 3 or not all(p.isdigit() for p in parts):
        return None
    return int(parts[0]), int(parts[1]), int(parts[2])


def version_in_range(version: str, introduced: str | None, fixed: str) -> bool:
    v = parse_version(version)
    hi = parse_version(fixed)
    if v is None or hi is None:
        return False
    lo = parse_version(introduced) if introduced is not None else (0, 0, 0)
    if lo is None:
        return False
    return lo <= v < hi


# Buckets de capacidade que precisam de feature homônima explícita (off por
# default). Buckets vazios não podem habilitar nenhuma crate.
REQUIRED_BUCKET_FEATURES = {"crypto", "embed", "mmap", "sandbox"}


def feature_dep_names(entries: list[str]) -> list[str]:
    out: list[str] = []
    for entry in entries:
        if entry.startswith("dep:"):
            out.append(entry[4:])
        elif "/" in entry:
            out.append(entry.split("/", 1)[0])
    return out


def feature_dep_activations(entries: list[str]) -> list[str]:
    """Deps opcionais ativadas explicitamente por `dep:<nome>`."""
    return [entry[4:] for entry in entries if entry.startswith("dep:")]


def main() -> int:
    cargo = tomllib.loads(
        (ROOT / "Cargo.toml").read_text(encoding="utf-8-sig")
    )
    allow = json.loads(
        (ROOT / "data" / "dependency_allowlist.json").read_text(encoding="utf-8")
    )
    lock = tomllib.loads(
        (ROOT / "Cargo.lock").read_text(encoding="utf-8-sig")
    )

    violations: list[str] = []
    if allow.get("schema") != "aether.dependency_allowlist/1":
        violations.append(f"schema de allowlist inesperado: {allow.get('schema')!r}")

    buckets: dict[str, list[str]] = {}
    for bucket, crates in allow.items():
        if bucket in {"schema", "note"}:
            continue
        if not isinstance(crates, list) or not all(isinstance(c, str) for c in crates):
            violations.append(f"bucket inválido na allowlist: {bucket}")
            continue
        buckets[bucket] = crates

    crate_bucket: dict[str, str] = {}
    for bucket, crates in buckets.items():
        for crate in crates:
            if crate in crate_bucket:
                violations.append(
                    f"crate {crate} em mais de um bucket: {crate_bucket[crate]}, {bucket}"
                )
            crate_bucket[crate] = bucket

    allowed = set(crate_bucket)
    deps_spec: dict[str, Any] = cargo.get("dependencies", {})
    deps = set(deps_spec)
    unknown = sorted(deps - allowed)
    stale = sorted(allowed - deps)
    if unknown:
        violations.append(f"dependências diretas fora da allowlist: {unknown}")
    if stale:
        violations.append(f"entradas obsoletas na allowlist: {stale}")

    features: dict[str, list[str]] = cargo.get("features", {})
    feature_names = set(features)

    # Cada dep opcional precisa ser habilitada por alguma feature declarada.
    optional = {
        name
        for name, spec in deps_spec.items()
        if isinstance(spec, dict) and spec.get("optional") is True
    }
    enabled_by: dict[str, list[str]] = {}
    feature_violations: list[str] = []
    for feature in sorted(feature_names):
        entries = features[feature]
        if not isinstance(entries, list):
            feature_violations.append(f"feature {feature} não é lista")
            continue
        for dep in feature_dep_names(entries):
            if dep not in deps:
                feature_violations.append(
                    f"feature {feature} referencia dep inexistente: {dep}"
                )
                continue
            if not any(
                entry == f"dep:{dep}" for entry in entries
            ):
                continue
            enabled_by.setdefault(dep, []).append(feature)
            if feature in FEATURE_BUCKETS:
                bucket = crate_bucket.get(dep)
                if bucket not in FEATURE_BUCKETS[feature]:
                    feature_violations.append(
                        f"feature {feature} habilita {dep} do bucket {bucket} "
                        f"(permitidos: {sorted(FEATURE_BUCKETS[feature])})"
                    )
        # Buckets vazios: a feature homônima não pode habilitar crate alguma.
        if feature in buckets and not buckets[feature]:
            dep_refs = feature_dep_activations(entries)
            if dep_refs:
                feature_violations.append(
                    f"bucket vazio {feature} habilita dependências: {dep_refs}"
                )

    for dep in sorted(deps):
        bucket = crate_bucket.get(dep)
        if dep in optional:
            if not enabled_by.get(dep):
                feature_violations.append(
                    f"dependência opcional {dep} não é habilitada por nenhuma feature"
                )
            continue
        if bucket != "core":
            feature_violations.append(
                f"dependência não opcional {dep} deve pertencer ao bucket core "
                f"(está em {bucket})"
            )
        if enabled_by.get(dep):
            feature_violations.append(
                f"dependência não opcional {dep} referenciada por feature: "
                f"{enabled_by[dep]}"
            )

    # Capacidades (inclusive vazias) precisam estar declaradas como feature
    # para o contrato de opt-in.
    for bucket in buckets:
        if bucket in REQUIRED_BUCKET_FEATURES and bucket not in feature_names:
            feature_violations.append(
                f"bucket {bucket} sem feature homônima em Cargo.toml"
            )

    # --- Cargo.lock transitivo ---------------------------------------------
    lock_violations: list[str] = []
    advisory_hits: list[dict[str, str]] = []
    packages = lock.get("package", [])
    if not isinstance(packages, list):
        lock_violations.append("Cargo.lock sem lista package")
        packages = []
    lock_version = lock.get("version")
    if lock_version not in (3, 4):
        lock_violations.append(f"Cargo.lock version inesperada: {lock_version!r}")

    workspace_members = set(cargo.get("workspace", {}).get("members", ["."]))
    workspace_pkg_names: set[str] = set()
    root_name = cargo.get("package", {}).get("name")
    if isinstance(root_name, str):
        workspace_pkg_names.add(root_name)
    for member in workspace_members:
        if member == ".":
            continue
        member_toml = ROOT / member / "Cargo.toml"
        if member_toml.exists():
            mt = tomllib.loads(member_toml.read_text(encoding="utf-8-sig"))
            mname = mt.get("package", {}).get("name")
            if isinstance(mname, str):
                workspace_pkg_names.add(mname)
        else:
            lock_violations.append(f"membro de workspace ausente: {member}")

    seen_pkgs: set[tuple[str, str]] = set()
    lock_names: set[str] = set()
    for pkg in packages:
        if not isinstance(pkg, dict):
            lock_violations.append("entrada de package inválida no Cargo.lock")
            continue
        name = pkg.get("name")
        version = pkg.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            lock_violations.append(f"package sem name/version: {pkg!r}")
            continue
        lock_names.add(name)
        key = (name, version)
        if key in seen_pkgs:
            lock_violations.append(f"package duplicado no lock: {name} {version}")
        seen_pkgs.add(key)
        if parse_version(version) is None:
            lock_violations.append(f"versão inválida no lock: {name} {version}")
        source = pkg.get("source")
        if source is None:
            if name not in workspace_pkg_names:
                lock_violations.append(
                    f"package sem source e fora do workspace: {name} {version}"
                )
        elif source != ALLOWED_REGISTRY:
            lock_violations.append(
                f"origem não permitida no lock: {name} {version} source={source!r}"
            )
        elif not isinstance(pkg.get("checksum"), str) or len(pkg["checksum"]) != 64:
            lock_violations.append(
                f"checksum ausente/inválido no lock: {name} {version}"
            )
        for adv_id, adv_crate, introduced, fixed in ADVISORIES:
            if name == adv_crate and version_in_range(version, introduced, fixed):
                advisory_hits.append(
                    {
                        "id": adv_id,
                        "crate": name,
                        "version": version,
                        "fixed": fixed,
                    }
                )
                lock_violations.append(
                    f"advisory {adv_id}: {name} {version} afetada (corrigido em {fixed})"
                )

    for member in sorted(workspace_pkg_names):
        if member not in lock_names:
            lock_violations.append(f"workspace member ausente do Cargo.lock: {member}")

    direct_missing = sorted(dep for dep in deps if dep not in lock_names)
    if direct_missing:
        lock_violations.append(
            f"dependências diretas ausentes do Cargo.lock: {direct_missing}"
        )

    violations.extend(feature_violations)
    violations.extend(lock_violations)

    report = {
        "ok": not violations,
        "direct_dependencies": len(deps),
        "lock_packages": len(packages),
        "unknown": unknown,
        "stale_allowlist": stale,
        "feature_violations": feature_violations,
        "lock_violations": lock_violations,
        "advisories": advisory_hits,
        "buckets": {k: len(v) for k, v in sorted(buckets.items())},
        "features": sorted(feature_names),
        "violations": violations,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())

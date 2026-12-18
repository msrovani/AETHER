#!/usr/bin/env python3
"""Gate de dependências do AETHER (docs/DEPENDENCY_POLICY.md).

Valida:
- dependências diretas, dev e build de TODOS os membros do workspace
  (`Cargo.toml` raiz + membros como `aether-decision`) contra
  `data/dependency_allowlist.json`;
- buckets de feature em modo fail-closed (feature desconhecida que ativa
  `dep:` falha o gate; capacidade vazia não pode habilitar crate);
- `Cargo.lock` completo: membros do workspace, dependências resolvidas,
  origem (somente crates.io ou path de workspace), checksum SHA-256 hex e
  versões;
- sincronia entre manifests e lock via `cargo metadata --locked`;
- advisories conhecidos (RustSec relevante para esta linha) sobre TODO o lock;
- entradas obsoletas na allowlist (`stale_allowlist`) também falham o gate.

Uso: python tools/deps_gate.py
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent

# Features do crate raiz que habilitam dependências opcionais e os buckets
# permitidos para cada uma. Modo fail-closed: qualquer feature fora deste mapa
# que ative `dep:` ou `<dep>/<subfeature>` falha o gate.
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
    "decision-pyo3": {"core"},
    "embed": {"embed"},
    "mmap": {"mmap"},
    "sandbox": {"sandbox"},
}

# Features permitidas em membros secundários do workspace (fail-closed).
MEMBER_FEATURE_BUCKETS: dict[str, dict[str, set[str]]] = {
    "aether_decision": {
        "pyo3": {"ffi"},
    },
}

# Buckets permitidos para dependências não-opcionais de membros secundários.
MEMBER_CORE_BUCKETS: dict[str, set[str]] = {
    "aether_decision": {"core", "agent"},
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
SHA256_HEX_RE = re.compile(r"^[0-9a-f]{64}$")

# Buckets de capacidade que precisam de feature homônima explícita (off por
# default). Buckets vazios não podem habilitar nenhuma crate.
REQUIRED_BUCKET_FEATURES = {"crypto", "embed", "mmap", "sandbox"}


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


def feature_dep_names(entries: list[str]) -> list[str]:
    out: list[str] = []
    for entry in entries:
        if entry.startswith("dep:"):
            out.append(entry[4:])
        elif "/" in entry:
            dep_part = entry.split("/", 1)[0]
            out.append(dep_part.rstrip("?"))
    return out


def feature_dep_activations(entries: list[str]) -> list[str]:
    """Deps opcionais ativadas explicitamente por `dep:<nome>`."""
    return [entry[4:] for entry in entries if entry.startswith("dep:")]


def find_cargo() -> str | None:
    env_cargo = os.environ.get("CARGO")
    if env_cargo and Path(env_cargo).exists():
        return env_cargo
    from_path = shutil.which("cargo")
    if from_path:
        return from_path
    home = Path.home()
    for name in ("cargo.exe", "cargo"):
        shim = home / ".cargo" / "bin" / name
        if shim.exists():
            return str(shim)
    toolchains = home / ".rustup" / "toolchains"
    if toolchains.exists():
        for prefix in ("stable", "nightly"):
            for tc in sorted(toolchains.glob(f"{prefix}-*")):
                for name in ("cargo.exe", "cargo"):
                    cand = tc / "bin" / name
                    if cand.exists():
                        return str(cand)
    return None


def verify_cargo_metadata_locked() -> tuple[bool, list[str]]:
    """Valida que Cargo.lock está sincronizado com todos os manifests."""
    cargo_bin = find_cargo()
    if not cargo_bin:
        return False, ["cargo não encontrado para validar `cargo metadata --locked`"]
    proc = subprocess.run(
        [cargo_bin, "metadata", "--locked", "--format-version", "1", "--no-deps"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        detail = (proc.stderr or proc.stdout).strip().splitlines()
        summary = detail[-1] if detail else f"exit={proc.returncode}"
        return False, [f"cargo metadata --locked falhou: {summary}"]
    return True, []


def validate_manifest_features(
    pkg_name: str,
    manifest: dict[str, Any],
    crate_bucket: dict[str, str],
    buckets: dict[str, list[str]],
    allowed_feature_buckets: dict[str, set[str]],
    allowed_core_buckets: set[str],
    is_root: bool,
) -> tuple[set[str], list[str]]:
    deps_spec: dict[str, Any] = manifest.get("dependencies", {})
    dev_spec: dict[str, Any] = manifest.get("dev-dependencies", {})
    build_spec: dict[str, Any] = manifest.get("build-dependencies", {})
    deps = set(deps_spec)
    all_deps = deps | set(dev_spec) | set(build_spec)

    features: dict[str, list[str]] = manifest.get("features", {})
    feature_names = set(features)
    optional = {
        name
        for name, spec in deps_spec.items()
        if isinstance(spec, dict) and spec.get("optional") is True
    }
    enabled_by: dict[str, list[str]] = {}
    violations: list[str] = []

    for feature in sorted(feature_names):
        entries = features[feature]
        if not isinstance(entries, list):
            violations.append(f"[{pkg_name}] feature {feature} não é lista")
            continue
        for entry in entries:
            if not isinstance(entry, str):
                violations.append(
                    f"[{pkg_name}] feature {feature} contém entrada não-string: {entry!r}"
                )
                continue
            if entry.startswith("dep:"):
                dep = entry[4:]
                if dep not in deps:
                    violations.append(
                        f"[{pkg_name}] feature {feature} referencia dep inexistente: {dep}"
                    )
                    continue
                enabled_by.setdefault(dep, []).append(feature)
                # Fail-closed: toda feature que ativa dep: precisa estar mapeada.
                if feature not in allowed_feature_buckets:
                    violations.append(
                        f"[{pkg_name}] feature desconhecida {feature} ativa dep:{dep} "
                        f"(fail-closed: declare em FEATURE_BUCKETS)"
                    )
                    continue
                bucket = crate_bucket.get(dep)
                if bucket not in allowed_feature_buckets[feature]:
                    violations.append(
                        f"[{pkg_name}] feature {feature} habilita {dep} do bucket {bucket} "
                        f"(permitidos: {sorted(allowed_feature_buckets[feature])})"
                    )
            elif "/" in entry:
                dep = entry.split("/", 1)[0].rstrip("?")
                if dep not in deps and dep not in feature_names:
                    violations.append(
                        f"[{pkg_name}] feature {feature} referencia dep/feature inexistente: {dep}"
                    )
                    continue
                if dep in deps:
                    if feature not in allowed_feature_buckets:
                        violations.append(
                            f"[{pkg_name}] feature desconhecida {feature} referencia {entry} "
                            f"(fail-closed: declare em FEATURE_BUCKETS)"
                        )
                        continue
                    bucket = crate_bucket.get(dep)
                    if bucket not in allowed_feature_buckets[feature]:
                        violations.append(
                            f"[{pkg_name}] feature {feature} propaga para {dep} do bucket {bucket} "
                            f"(permitidos: {sorted(allowed_feature_buckets[feature])})"
                        )
        # Buckets vazios (no crate raiz): a feature homônima não pode habilitar crate alguma.
        if is_root and feature in buckets and not buckets[feature]:
            dep_refs = feature_dep_activations(entries)
            if dep_refs:
                violations.append(
                    f"[{pkg_name}] bucket vazio {feature} habilita dependências: {dep_refs}"
                )

    for dep in sorted(deps):
        bucket = crate_bucket.get(dep)
        if dep in optional:
            if not enabled_by.get(dep):
                violations.append(
                    f"[{pkg_name}] dependência opcional {dep} não é habilitada por nenhuma feature"
                )
            continue
        if bucket not in allowed_core_buckets:
            violations.append(
                f"[{pkg_name}] dependência não opcional {dep} deve pertencer a "
                f"{sorted(allowed_core_buckets)} (está em {bucket})"
            )
        if enabled_by.get(dep):
            violations.append(
                f"[{pkg_name}] dependência não opcional {dep} referenciada por feature: "
                f"{enabled_by[dep]}"
            )

    for dep in sorted(dev_spec):
        bucket = crate_bucket.get(dep)
        if bucket != "dev":
            violations.append(
                f"[{pkg_name}] dev-dependency {dep} deve pertencer ao bucket dev "
                f"(está em {bucket})"
            )

    for dep in sorted(build_spec):
        bucket = crate_bucket.get(dep)
        if bucket not in {"core", "dev"}:
            violations.append(
                f"[{pkg_name}] build-dependency {dep} em bucket não permitido: {bucket}"
            )

    if is_root:
        for bucket in buckets:
            if bucket in REQUIRED_BUCKET_FEATURES and bucket not in feature_names:
                violations.append(
                    f"bucket {bucket} sem feature homônima em Cargo.toml"
                )

    return all_deps, violations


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

    # --- Workspace completo (raiz + todos os membros) ----------------------
    workspace_members = list(cargo.get("workspace", {}).get("members", ["."]))
    workspace_pkg_names: set[str] = set()
    all_workspace_deps: set[str] = set()
    feature_violations: list[str] = []
    lock_violations: list[str] = []

    root_name = cargo.get("package", {}).get("name", "root")
    if isinstance(root_name, str):
        workspace_pkg_names.add(root_name)
    root_deps, root_fviol = validate_manifest_features(
        pkg_name=str(root_name),
        manifest=cargo,
        crate_bucket=crate_bucket,
        buckets=buckets,
        allowed_feature_buckets=FEATURE_BUCKETS,
        allowed_core_buckets={"core"},
        is_root=True,
    )
    all_workspace_deps |= root_deps
    feature_violations.extend(root_fviol)

    for member in workspace_members:
        if member == ".":
            continue
        member_toml = ROOT / member / "Cargo.toml"
        if not member_toml.exists():
            lock_violations.append(f"membro de workspace ausente: {member}")
            continue
        mt = tomllib.loads(member_toml.read_text(encoding="utf-8-sig"))
        mname = mt.get("package", {}).get("name")
        if not isinstance(mname, str):
            lock_violations.append(f"membro sem package.name: {member}")
            continue
        workspace_pkg_names.add(mname)
        m_deps, m_fviol = validate_manifest_features(
            pkg_name=mname,
            manifest=mt,
            crate_bucket=crate_bucket,
            buckets=buckets,
            allowed_feature_buckets=MEMBER_FEATURE_BUCKETS.get(mname, {}),
            allowed_core_buckets=MEMBER_CORE_BUCKETS.get(mname, {"core"}),
            is_root=False,
        )
        all_workspace_deps |= m_deps
        feature_violations.extend(m_fviol)

    unknown = sorted(all_workspace_deps - allowed)
    stale = sorted(allowed - all_workspace_deps)
    if unknown:
        violations.append(f"dependências diretas/dev fora da allowlist: {unknown}")
    if stale:
        violations.append(f"entradas obsoletas na allowlist: {stale}")

    # --- cargo metadata --locked -------------------------------------------
    metadata_ok, metadata_viols = verify_cargo_metadata_locked()
    lock_violations.extend(metadata_viols)

    # --- Cargo.lock transitivo ---------------------------------------------
    advisory_hits: list[dict[str, str]] = []
    packages = lock.get("package", [])
    if not isinstance(packages, list):
        lock_violations.append("Cargo.lock sem lista package")
        packages = []
    lock_version = lock.get("version")
    if lock_version not in (3, 4):
        lock_violations.append(f"Cargo.lock version inesperada: {lock_version!r}")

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
        else:
            checksum = pkg.get("checksum")
            if not isinstance(checksum, str) or not SHA256_HEX_RE.match(checksum):
                lock_violations.append(
                    f"checksum SHA-256 ausente/inválido no lock: {name} {version}"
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

    direct_missing = sorted(dep for dep in all_workspace_deps if dep not in lock_names)
    if direct_missing:
        lock_violations.append(
            f"dependências diretas/dev ausentes do Cargo.lock: {direct_missing}"
        )

    violations.extend(feature_violations)
    violations.extend(lock_violations)

    report = {
        "ok": not violations,
        "workspace_members": sorted(workspace_pkg_names),
        "direct_dependencies": len(all_workspace_deps),
        "lock_packages": len(packages),
        "cargo_metadata_locked": metadata_ok,
        "unknown": unknown,
        "stale_allowlist": stale,
        "feature_violations": feature_violations,
        "lock_violations": lock_violations,
        "advisories": advisory_hits,
        "buckets": {k: len(v) for k, v in sorted(buckets.items())},
        "features": sorted(cargo.get("features", {})),
        "violations": violations,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())

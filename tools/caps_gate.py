#!/usr/bin/env python3
"""Gate de capacidades por módulo do AETHER (docs/CAPS.md).

Prova, em modo fail-closed, que cada grupo de módulos só exerce as
capacidades declaradas em `data/caps_manifest.json`, por duas camadas:

- tokens por módulo: scanner por linha sobre os `.rs` do grupo, com
  comentários (`//` e `/* */`) removidos por máquina de estados que
  preserva a contagem de linhas e respeita string literals;
- imports PE: parser PE/COFF (somente stdlib) da tabela de imports do
  binário, contra `pe.allow_dlls` / `pe.allow_prefixes`.

Uso (a partir da raiz do repo):
    python tools/caps_gate.py --manifest data/caps_manifest.json [--pe CAMINHO] [--json] [--selftest]

Saída JSON: {"ok", "mode", "violations", "pe_violations",
"stale_excepts", "errors"}. Exit: `report` = 0 mesmo com violações
(exceto erros de schema = 1); `enforce` = 1 se houver violações,
violações PE, exceções obsoletas ou erros.
"""

from __future__ import annotations

import argparse
import json
import os
import struct
import sys
import tempfile
from pathlib import Path

TAXONOMY = {"fs", "net", "process", "ffi", "unsafe", "gpu", "jit"}
TOP_KEYS = {"version", "mode", "caps", "modules", "pe"}


def _norm_relpath(p: str) -> str:
    """Normaliza um caminho relativo para '/' (e remove './' inicial)."""
    norm = str(p).replace("\\", "/")
    while norm.startswith("./"):
        norm = norm[2:]
    return norm


def load_manifest(path):
    """Lê e valida o manifesto de caps (fail-closed).

    Levanta `ValueError` em qualquer erro de schema: chave top-level
    desconhecida ou ausente, `version`/`mode` inválidos, cap definida fora
    da taxonomia, cap desconhecida em `modules[].caps`/`except`, path de
    módulo inexistente no disco ou arquivo de `except` inexistente.
    Caminhos são relativos à raiz do repo (cwd) e normalizados com '/'.
    """
    man_path = Path(path)
    try:
        raw = man_path.read_text(encoding="utf-8")
    except OSError as exc:
        raise ValueError(f"manifesto unreadable ({path}): {exc}") from exc
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise ValueError(f"manifesto JSON inválido ({path}): {exc}") from exc

    def fail(msg):
        raise ValueError(msg)

    if not isinstance(data, dict):
        fail("manifesto deve ser um objeto JSON")
    unknown = sorted(set(data) - TOP_KEYS)
    if unknown:
        fail(f"chaves top-level desconhecidas no manifesto: {unknown}")
    missing = sorted(TOP_KEYS - set(data))
    if missing:
        fail(f"chaves top-level ausentes no manifesto: {missing}")
    if data["version"] != 1:
        fail(f"version do manifesto deve ser 1, obtido {data['version']!r}")
    if data["mode"] not in ("report", "enforce"):
        fail(f"mode inválido: {data['mode']!r} (esperado 'report' ou 'enforce')")

    root = Path.cwd()

    caps = data["caps"]
    if not isinstance(caps, dict) or not caps:
        fail("caps deve ser um objeto não-vazio {cap: {tokens: [...]}}")
    for cap, spec in caps.items():
        if cap not in TAXONOMY:
            fail(
                f"cap definida fora da taxonomia: {cap!r} "
                f"(permitidas: {sorted(TAXONOMY)})"
            )
        if not isinstance(spec, dict):
            fail(f"caps[{cap!r}] deve ser um objeto com 'tokens'")
        extra = sorted(set(spec) - {"tokens"})
        if extra:
            fail(f"caps[{cap!r}] com chaves desconhecidas: {extra}")
        tokens = spec.get("tokens")
        if (
            not isinstance(tokens, list)
            or not tokens
            or not all(isinstance(t, str) and t for t in tokens)
        ):
            fail(f"caps[{cap!r}].tokens deve ser lista não-vazia de strings")

    modules = data["modules"]
    if not isinstance(modules, list):
        fail("modules deve ser uma lista")
    for idx, mod in enumerate(modules):
        where = f"modules[{idx}]"
        if not isinstance(mod, dict):
            fail(f"{where} deve ser um objeto")
        extra = sorted(set(mod) - {"path", "caps", "except"})
        if extra:
            fail(f"{where} com chaves desconhecidas: {extra}")
        if "path" not in mod or "caps" not in mod:
            fail(f"{where} exige 'path' e 'caps'")
        if not isinstance(mod["path"], str) or not mod["path"]:
            fail(f"{where}.path deve ser string não-vazia")
        mod["path"] = _norm_relpath(mod["path"])
        if not (root / mod["path"]).exists():
            fail(f"{where}.path inexistente no disco: {mod['path']}")
        declared = mod["caps"]
        if not isinstance(declared, list) or not all(
            isinstance(c, str) for c in declared
        ):
            fail(f"{where}.caps deve ser lista de strings")
        for cap in declared:
            if cap not in TAXONOMY or cap not in caps:
                fail(f"cap desconhecida em {where}.caps: {cap!r}")
        except_map = mod.get("except", {})
        if not isinstance(except_map, dict):
            fail(f"{where}.except deve ser um objeto {{arquivo: [caps]}}")
        normalized_except = {}
        for file_raw, cap_list in except_map.items():
            if not isinstance(file_raw, str) or not file_raw:
                fail(f"{where}.except com chave inválida: {file_raw!r}")
            file_norm = _norm_relpath(file_raw)
            if not (root / file_norm).is_file():
                fail(f"arquivo de except inexistente: {file_norm}")
            if not isinstance(cap_list, list) or not all(
                isinstance(c, str) for c in cap_list
            ):
                fail(f"{where}.except[{file_norm!r}] deve ser lista de strings")
            for cap in cap_list:
                if cap not in TAXONOMY or cap not in caps:
                    fail(f"cap desconhecida em {where}.except[{file_norm!r}]: {cap!r}")
            normalized_except[file_norm] = list(cap_list)
        if "except" in mod:
            mod["except"] = normalized_except

    pe = data["pe"]
    if not isinstance(pe, dict):
        fail("pe deve ser um objeto")
    extra = sorted(set(pe) - {"binary", "allow_dlls", "allow_prefixes"})
    if extra:
        fail(f"pe com chaves desconhecidas: {extra}")
    for key in ("binary", "allow_dlls", "allow_prefixes"):
        if key not in pe:
            fail(f"pe exige {key!r}")
    if not isinstance(pe["binary"], str) or not pe["binary"]:
        fail("pe.binary deve ser string não-vazia")
    for key in ("allow_dlls", "allow_prefixes"):
        if not isinstance(pe[key], list) or not all(
            isinstance(v, str) and v for v in pe[key]
        ):
            fail(f"pe.{key} deve ser lista de strings não-vazias")

    return data


def _raw_string_end(text, i):
    """Fim (índice após a aspa de fechamento) de uma raw string `r#"..."#`
    iniciada em `text[i] == 'r'`; `None` se não for raw string."""
    n = len(text)
    j = i + 1
    hashes = 0
    while j < n and text[j] == "#":
        hashes += 1
        j += 1
    if j >= n or text[j] != '"':
        return None
    close = '"' + "#" * hashes
    k = text.find(close, j + 1)
    return n if k == -1 else k + len(close)


def _char_literal_end(text, i):
    """Fim (índice após a aspa) de um char literal Rust iniciado em
    `text[i] == "'"`; `None` para lifetime/label (`'a`, `'static`)."""
    n = len(text)
    if i + 2 < n and text[i + 1] == "\\":
        esc = text[i + 2]
        if esc == "x":
            j = i + 6  # \xNN seguido de aspa
        elif esc == "u":
            k = text.find("}", i + 3)
            if k == -1:
                return None
            j = k + 2  # pula '}'
        else:
            j = i + 4  # \n, \', \\ etc.: backslash+char+aspa
        if j <= n and j - 1 < n and text[j - 1] == "'":
            return j
        return None
    if i + 2 < n and text[i + 1] != "\n" and text[i + 2] == "'":
        return i + 3
    return None


def strip_comments(text):
    """Remove comentários `//` e `/* */` preservando linhas e colunas.

    Caracteres de comentário viram espaços; `\n` é mantido, então a
    contagem de linhas do resultado é idêntica à do original. São
    respeitados: strings `"..."` (com escapes), raw strings `r"..."`/
    `r#"..."#` (qualquer número de `#`), char literals como `'x'`, `'\\''`,
    `'"'` e `'\\u{...}'` — lifetimes/labels (`'a`, `'static`) não abrem char.
    Comentários de bloco aninhados (`/* /* */ */`) seguem a semântica Rust.
    """
    chars = list(text)
    n = len(text)
    i = 0
    state = "normal"  # normal | string | line | block
    depth = 0
    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if state == "normal":
            if c == "r":
                end = _raw_string_end(text, i)
                if end is not None:
                    i = end
                    continue
                i += 1
            elif c == "'":
                end = _char_literal_end(text, i)
                i = end if end is not None else i + 1
            elif c == '"':
                state = "string"
                i += 1
            elif c == "/" and nxt == "/":
                chars[i] = " "
                chars[i + 1] = " "
                i += 2
                state = "line"
            elif c == "/" and nxt == "*":
                chars[i] = " "
                chars[i + 1] = " "
                i += 2
                state = "block"
                depth = 1
            else:
                i += 1
        elif state == "string":
            if c == "\\":
                i += 2  # pula o caractere escapado (ex.: \" não fecha)
            elif c == '"':
                state = "normal"
                i += 1
            else:
                i += 1
        elif state == "line":
            if c == "\n":
                state = "normal"
                i += 1
            else:
                chars[i] = " "
                i += 1
        else:  # block comment (aninhável, como no Rust)
            if c == "/" and nxt == "*":
                chars[i] = " "
                chars[i + 1] = " "
                i += 2
                depth += 1
            elif c == "*" and nxt == "/":
                chars[i] = " "
                chars[i + 1] = " "
                i += 2
                depth -= 1
                if depth == 0:
                    state = "normal"
            else:
                if c != "\n":
                    chars[i] = " "
                i += 1
    return "".join(chars)


def _module_files(norm_path):
    """Arquivos `.rs` de um grupo: walker ordenado se diretório, senão o arquivo."""
    base = Path(norm_path)
    if base.is_dir():
        return sorted(
            (p for p in base.rglob("*.rs") if p.is_file()),
            key=lambda p: p.as_posix(),
        )
    return [base]


def _rel_posix(p):
    """Caminho relativo à cwd (raiz do repo), normalizado com '/'."""
    try:
        return _norm_relpath(p.relative_to(Path.cwd()).as_posix())
    except ValueError:
        return _norm_relpath(p.as_posix())


def scan_modules(manifest):
    """Varre os módulos do manifesto e devolve violações + excepts obsoletas.

    Retorna `{"violations": [{"file","line","token","cap"}], "stale_excepts":
    [{"file","cap"}]}`. Violação: token da cap aparece (fora de comentário)
    e a cap não está em `modules[].caps` nem no `except` daquele arquivo.
    Stale except: entrada de `except` cuja cap nunca casou nenhum token
    naquele arquivo.
    """
    violations = []
    stale_excepts = []
    caps_def = manifest.get("caps", {})

    def _owner(rel):
        """Módulo que governa o arquivo: o de prefixo mais longo (partição)."""
        best = None
        for m in manifest.get("modules", []):
            p = _norm_relpath(m["path"]).rstrip("/")
            if rel == p or rel.startswith(p + "/"):
                if best is None or len(p) > len(best):
                    best = p
        return best

    for mod in manifest.get("modules", []):
        allowed = set(mod.get("caps", []))
        except_map = {
            _norm_relpath(f): list(cs) for f, cs in mod.get("except", {}).items()
        }
        except_used = set()  # pares (arquivo, cap) de except que casaram token
        for fpath in _module_files(mod["path"]):
            rel = _rel_posix(fpath)
            if _owner(rel) != _norm_relpath(mod["path"]).rstrip("/"):
                continue  # governado por módulo filho (prefixo mais longo)
            except_caps = set(except_map.get(rel, []))
            text = fpath.read_text(encoding="utf-8", errors="replace")
            lines = strip_comments(text).splitlines()
            for lineno, line in enumerate(lines, 1):
                for cap, spec in caps_def.items():
                    for token in spec.get("tokens", []):
                        if token and token in line:
                            if cap in except_caps:
                                except_used.add((rel, cap))
                            if cap not in allowed and cap not in except_caps:
                                violations.append(
                                    {
                                        "file": rel,
                                        "line": lineno,
                                        "token": token,
                                        "cap": cap,
                                    }
                                )
        for file_norm, cap_list in except_map.items():
            for cap in cap_list:
                if (file_norm, cap) not in except_used:
                    stale_excepts.append({"file": file_norm, "cap": cap})

    # Fail-closed de cobertura: todo `.rs` sob `src/` precisa de módulo dono;
    # arquivo novo fora dos caminhos do manifesto vira erro, não silêncio.
    errors = []
    src_root = Path("src")
    if src_root.is_dir():
        for p in sorted(src_root.rglob("*.rs"), key=lambda q: q.as_posix()):
            rel = _rel_posix(p)
            if _owner(rel) is None:
                errors.append(f"arquivo .rs sem módulo dono no manifesto: {rel}")
    return {"violations": violations, "stale_excepts": stale_excepts, "errors": errors}


def scan_pe_imports(exe_path):
    """Lista (lowercase) as DLLs da import table de um PE/COFF.

    Parseia com `struct`: `e_lfanew` em 0x3C, assinatura `PE\\0\\0`, header
    COFF (20B), optional header PE32 (0x10b, data directories em +96) ou
    PE32+ (0x20b, +112) — diretório 1 é a import table. Converte RVA→offset
    pelas seções (VirtualAddress/SizeOfRawData/PointerToRawData), lê os
    descritores de 20B (Name RVA no offset 12) e os nomes null-terminated.
    """
    data = Path(exe_path).read_bytes()

    def need(cond, msg):
        if not cond:
            raise ValueError(f"PE inválido ({exe_path}): {msg}")

    need(len(data) >= 0x40, "arquivo menor que o DOS header")
    (e_lfanew,) = struct.unpack_from("<I", data, 0x3C)
    need(
        e_lfanew + 4 <= len(data) and data[e_lfanew : e_lfanew + 4] == b"PE\0\0",
        "assinatura PE não encontrada em e_lfanew",
    )
    coff = e_lfanew + 4
    need(coff + 20 <= len(data), "COFF header truncado")
    (_machine, n_sections, _ts, _symtab, _nsyms, opt_size, _chars) = struct.unpack_from(
        "<HHIIIHH", data, coff
    )
    opt = coff + 20
    need(
        opt + 2 <= len(data) and opt + opt_size <= len(data),
        "optional header truncado/fora do arquivo",
    )
    (magic,) = struct.unpack_from("<H", data, opt)
    if magic == 0x10B:  # PE32
        dd_off = opt + 96
    elif magic == 0x20B:  # PE32+
        dd_off = opt + 112
    else:
        raise ValueError(
            f"PE inválido ({exe_path}): magic de optional header desconhecido "
            f"0x{magic:x} (esperado 0x10b ou 0x20b)"
        )
    need(
        dd_off + 16 <= opt + opt_size,
        "data directory de imports (índice 1) fora do optional header",
    )
    imp_rva, imp_size = struct.unpack_from("<II", data, dd_off + 8)
    if imp_rva == 0:
        return []

    sections = []  # (VirtualAddress, SizeOfRawData, PointerToRawData, VirtualSize)
    sec_off = opt + opt_size
    for idx in range(n_sections):
        off = sec_off + idx * 40
        need(off + 40 <= len(data), "section header truncado")
        vsize, va, raw_size, raw_ptr = struct.unpack_from("<IIII", data, off + 8)
        sections.append((va, raw_size, raw_ptr, vsize))

    def rva_to_off(rva):
        for va, raw_size, raw_ptr, vsize in sections:
            span = raw_size if raw_size else vsize
            if va <= rva < va + span:
                return raw_ptr + (rva - va)
        # RVAs na região de headers mapeiam 1:1 para o início do arquivo.
        if sections and rva < min(va for va, _, _, _ in sections):
            return rva
        raise ValueError(
            f"PE inválido ({exe_path}): RVA 0x{rva:x} fora de todas as seções"
        )

    dlls = []
    desc_off = rva_to_off(imp_rva)
    start = desc_off
    count = 0
    max_descs = imp_size // 20 if imp_size else 10000
    while count <= max_descs:
        need(desc_off + 20 <= len(data), "import descriptor truncado")
        _orig_first, _ts2, _fwd, name_rva, _first = struct.unpack_from(
            "<IIIII", data, desc_off
        )
        if name_rva == 0:
            break  # descritor totalmente zerado: fim da tabela
        name_off = rva_to_off(name_rva)
        end = data.find(b"\0", name_off)
        need(end != -1, "nome de DLL sem terminador NUL")
        name = data[name_off:end].decode("ascii", errors="replace").strip().lower()
        if name:
            dlls.append(name)
        desc_off += 20
        count += 1
        if imp_size and desc_off - start >= imp_size:
            break
    return dlls


def check_pe(dlls, pe_cfg):
    """Violações PE: DLL fora de `allow_dlls` e sem prefixo em `allow_prefixes`.

    Devolve `[{"dll": <nome lowercase>}]`, na ordem de entrada.
    """
    allow = {str(d).lower() for d in pe_cfg.get("allow_dlls", [])}
    prefixes = [str(p).lower() for p in pe_cfg.get("allow_prefixes", [])]
    violations = []
    for dll in dlls:
        low = str(dll).lower()
        if low not in allow and not any(low.startswith(p) for p in prefixes):
            violations.append({"dll": low})
    return violations


# ---------------------------------------------------------------------------
# Selftest (TDD): 9 cenários em tempdir; exit 0 só se todos passarem.
# ---------------------------------------------------------------------------


def _base_manifest(modules):
    return {
        "version": 1,
        "mode": "report",
        "caps": {
            "fs": {"tokens": ["std::fs", "OpenOptions", "std::fs::File"]},
            "net": {"tokens": ["std::net", "TcpStream"]},
        },
        "modules": modules,
        "pe": {
            "binary": "aether-organism",
            "allow_dlls": ["kernel32.dll"],
            "allow_prefixes": [],
        },
    }


def _write_text(rel, text):
    p = Path(rel)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")
    return p


def _write_manifest(case_dir, manifest):
    p = Path(case_dir) / "manifest.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(manifest), encoding="utf-8")
    return p


def _scenario1():
    # "std::fs" em módulo caps:[] -> exatamente 1 violação fs.
    _write_text("s1/src/a.rs", "use std::fs;\n")
    path = _write_manifest("s1", _base_manifest([{"path": "s1/src", "caps": []}]))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    violations = result["violations"]
    assert len(violations) == 1, f"esperado 1 violação, obtido {violations!r}"
    v = violations[0]
    assert v["cap"] == "fs" and v["token"] == "std::fs", v
    assert v["file"] == "s1/src/a.rs" and v["line"] == 1, v


def _scenario2():
    # Mesmo arquivo com except fs -> 0 violações (e except não-obsoleto).
    _write_text("s2/src/a.rs", "use std::fs;\n")
    module = {"path": "s2/src", "caps": [], "except": {"s2/src/a.rs": ["fs"]}}
    path = _write_manifest("s2", _base_manifest([module]))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    assert result["violations"] == [], result["violations"]
    assert result["stale_excepts"] == [], result["stale_excepts"]


def _scenario3():
    # Tokens só em comentário -> 0 violações (strip // e /* */).
    _write_text(
        "s3/src/b.rs",
        "// std::fs\n"
        "/* std::net */\n"
        "fn g<'a>(x: &'a str) -> &'a str { x } // std::net\n"
        "/* multi\n"
        "std::fs\n"
        "linha */ fn h() {}\n",
    )
    path = _write_manifest("s3", _base_manifest([{"path": "s3/src", "caps": []}]))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    assert result["violations"] == [], result["violations"]


def _pe_fixture_bytes():
    # PE32+ mínimo: DOS header, assinatura PE, COFF, optional header com
    # data directory 1 (imports) apontando para um descritor cuja DLL é
    # ws2_32.dll, numa seção .idata (RVA 0x1000 -> raw offset 0x200).
    buf = bytearray(1024)
    struct.pack_into("<H", buf, 0, 0x5A4D)  # "MZ"
    struct.pack_into("<I", buf, 0x3C, 64)  # e_lfanew
    buf[64:68] = b"PE\0\0"
    opt_off = 68 + 20  # após assinatura + COFF (20B)
    struct.pack_into("<HHIIIHH", buf, 68, 0x8664, 1, 0, 0, 0, 240, 0)
    struct.pack_into("<H", buf, opt_off, 0x20B)  # PE32+ magic
    struct.pack_into("<I", buf, opt_off + 108, 16)  # NumberOfRvaAndSizes
    # Data directory 1 (import table): RVA 0x1000, size 40 (2 descritores).
    struct.pack_into("<II", buf, opt_off + 112 + 8, 0x1000, 40)
    sec_off = opt_off + 240
    buf[sec_off : sec_off + 8] = b".idata\0\0"
    struct.pack_into("<IIII", buf, sec_off + 8, 0x200, 0x1000, 0x200, 0x200)
    # Descritor em RVA 0x1000 (offset 0x200): Name RVA no campo +12.
    struct.pack_into("<IIIII", buf, 0x200, 0, 0, 0, 0x1028, 0)
    buf[0x228 : 0x228 + len(b"ws2_32.dll\0")] = b"ws2_32.dll\0"
    return bytes(buf)


def _scenario4():
    p = Path("s4/fixture.exe")
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(_pe_fixture_bytes())
    dlls = scan_pe_imports(p)
    assert "ws2_32.dll" in dlls, dlls


def _scenario5():
    # Cap desconhecida em module -> ValueError (fail-closed).
    _write_text("s5/src/a.rs", "fn f() {}\n")
    module = {"path": "s5/src", "caps": ["bogus"]}
    path = _write_manifest("s5", _base_manifest([module]))
    try:
        load_manifest(path)
    except ValueError:
        return
    raise AssertionError("cap desconhecida não levantou ValueError")


def _scenario6():
    # except apontando para arquivo inexistente -> ValueError.
    _write_text("s6/src/a.rs", "fn f() {}\n")
    module = {"path": "s6/src", "caps": [], "except": {"s6/src/nope.rs": ["fs"]}}
    path = _write_manifest("s6", _base_manifest([module]))
    try:
        load_manifest(path)
    except ValueError:
        return
    raise AssertionError("except inexistente não levantou ValueError")


def _scenario7():
    # Módulos aninhados: o prefixo mais longo governa cada arquivo (sem scan
    # duplicado do pai sobre o filho). top.rs (pai caps:[]) viola; sub/ (fs) não.
    _write_text("s7/src/top.rs", "use std::fs;\n")
    _write_text("s7/src/sub/inner.rs", "use std::fs;\n")
    modules = [
        {"path": "s7/src", "caps": []},
        {"path": "s7/src/sub", "caps": ["fs"]},
    ]
    path = _write_manifest("s7", _base_manifest(modules))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    violations = result["violations"]
    assert len(violations) == 1, f"esperado 1 violação, obtido {violations!r}"
    assert violations[0]["file"] == "s7/src/top.rs", violations


def _scenario8():
    # Fail-closed: todo `.rs` de `src/` precisa de módulo dono; arquivo sem
    # dono entra em `errors` (enforce/report não o ignoram em silêncio).
    _write_text("src/owned/a.rs", "fn ok() {}\n")
    _write_text("src/orphan.rs", "fn solto() {}\n")
    path = _write_manifest("s8", _base_manifest([{"path": "src/owned", "caps": []}]))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    errors = result.get("errors", [])
    assert any("src/orphan.rs" in e for e in errors), errors


def _scenario9():
    # strip_comments: char literal '"' não desincroniza strings (comentário
    # seguinte continua stripped) e raw string r#"..."# com `/*` não esconde
    # código real (falso negativo).
    _write_text(
        "s9/src/c.rs",
        "fn f() {\n"
        "    let q = '\"'; // std::net\n"
        "    let z = '\\''; /* std::net */\n"
        "}\n",
    )
    _write_text(
        "s9/src/d.rs",
        'fn g() {\n    let r = r#"/*"#;\n    use std::fs;\n}\n',
    )
    path = _write_manifest("s9", _base_manifest([{"path": "s9/src", "caps": []}]))
    manifest = load_manifest(path)
    result = scan_modules(manifest)
    violations = [(v["file"], v["line"], v["cap"]) for v in result["violations"]]
    assert violations == [("s9/src/d.rs", 3, "fs")], violations


def run_selftest() -> int:
    scenarios = [
        ("cenario1 token fs sem cap -> 1 violacao", _scenario1),
        ("cenario2 except fs -> 0 violacoes", _scenario2),
        ("cenario3 tokens so em comentario -> 0 violacoes", _scenario3),
        ("cenario4 PE fixture detecta ws2_32.dll", _scenario4),
        ("cenario5 cap desconhecida -> ValueError", _scenario5),
        ("cenario6 except inexistente -> ValueError", _scenario6),
        ("cenario7 modulo aninhado governa pelo prefixo mais longo", _scenario7),
        ("cenario8 arquivo .rs sem dono em src/ -> error", _scenario8),
        ("cenario9 char '\"' e raw string no strip_comments", _scenario9),
    ]
    passed = 0
    with tempfile.TemporaryDirectory() as td:
        orig = os.getcwd()
        try:
            os.chdir(td)
            for name, fn in scenarios:
                try:
                    fn()
                except Exception as exc:  # noqa: BLE001 - selftest reporta tudo
                    print(f"FAIL {name}: {type(exc).__name__}: {exc}")
                else:
                    passed += 1
                    print(f"PASS {name}")
        finally:
            os.chdir(orig)
    total = len(scenarios)
    print(f"selftest: {passed}/{total} PASS")
    return 0 if passed == total else 1


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description="Gate de capacidades por módulo (docs/CAPS.md)"
    )
    parser.add_argument(
        "--manifest",
        default="data/caps_manifest.json",
        help="manifesto de caps (relativo à raiz do repo)",
    )
    parser.add_argument(
        "--pe", default=None, help="caminho do executável para varredura PE"
    )
    parser.add_argument("--json", action="store_true", help="saída em JSON")
    parser.add_argument(
        "--selftest", action="store_true", help="roda os 9 cenários em tempdir"
    )
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    errors: list[str] = []
    violations: list[dict] = []
    pe_violations: list[dict] = []
    stale_excepts: list = []
    mode = "report"
    try:
        manifest = load_manifest(args.manifest)
    except (ValueError, OSError) as exc:
        errors.append(str(exc))
    else:
        mode = manifest.get("mode", "report")
        scanned = scan_modules(manifest)
        violations = scanned["violations"]
        stale_excepts = scanned["stale_excepts"]
        errors.extend(scanned.get("errors", []))
        if args.pe:
            try:
                dlls = scan_pe_imports(args.pe)
                pe_violations = check_pe(dlls, manifest.get("pe", {}))
            except (ValueError, OSError) as exc:
                errors.append(f"PE: {exc}")

    ok = not (violations or pe_violations or stale_excepts or errors)
    result = {
        "ok": ok,
        "mode": mode,
        "violations": violations,
        "pe_violations": pe_violations,
        "stale_excepts": stale_excepts,
        "errors": errors,
    }
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print(
            f"mode={mode} ok={ok} violations={len(violations)} "
            f"pe_violations={len(pe_violations)} stale_excepts={len(stale_excepts)} "
            f"errors={len(errors)}"
        )
        for v in violations:
            print(f"  {v['file']}:{v['line']}: [{v['cap']}] {v['token']}")
        for pv in pe_violations:
            print(f"  PE [{pv.get('dll')}]")
        for s in stale_excepts:
            print(f"  stale except: {s}")
        for e in errors:
            print(f"  error: {e}")

    if errors:
        return 1
    if mode == "enforce" and not ok:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

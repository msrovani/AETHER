#!/usr/bin/env bash
# Verifica a Definição de Pronto da ARCHITECTURE.md §8 em modo headless.
#
# O organismo deve, na mesma execução (pós-warmup, não apenas no último quadro):
#   * manter min(R) > 0.95 após o warmup;
#   * reduzir a entropia espectral após a interferência (max(redução) < 0);
#   * manter H(s*) < H(s0) estritamente após o warmup.
#
# Uso:
#   scripts/check_organism.sh [duração] [caminho do binário]
#
# Sem o segundo argumento usa `cargo run --release`; no Windows, onde o cargo
# não está no PATH, passe o binário ja compilado (ex.:
# `scripts/check_organism.sh 10s target/release/aether-organism.exe`).
set -uo pipefail

DUR="${1:-10s}"
BIN="${2:-}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOG="$(mktemp 2>/dev/null || echo "/tmp/aether-dod.$$")"
trap 'rm -f "$LOG"' EXIT

cd "$ROOT" || exit 1

if [[ -n "$BIN" ]]; then
  "$BIN" --duration "$DUR" --plain >"$LOG" 2>&1
else
  cargo run --release --quiet --bin aether-organism -- --duration "$DUR" --plain >"$LOG" 2>&1
fi
rc=$?
if [[ "$rc" -ne 0 ]]; then
  echo "DOD_FAIL exec=$rc" >&2
  tail -n 20 "$LOG" >&2
  exit 1
fi

# Extrai todas as séries temporais e verifica o mínimo/pior caso pós-warmup
# (descarta os 20% iniciais quando há >= 3 amostras, nunca aceitando só o último).
R_VALS="$(grep -oE -- 'R = -?[0-9]+\.[0-9]+' "$LOG" | grep -oE -- '-?[0-9]+\.[0-9]+')"
RED_VALS="$(grep -oE -- 'redução = -?[0-9]+\.[0-9]+' "$LOG" | grep -oE -- '-?[0-9]+\.[0-9]+')"
H_LINES="$(grep -E 'H\(s\*\) = ' "$LOG")"

if [[ -z "$R_VALS" || -z "$RED_VALS" || -z "$H_LINES" ]]; then
  echo "DOD_FAIL metrica_ausente" >&2
  tail -n 20 "$LOG" >&2
  exit 1
fi

veredito="$(awk '
  function warmup_skip(n) {
    if (n < 3) return 0
    s = int(n * 0.2)
    return (s < 1 ? 1 : s)
  }
  FILENAME == ARGV[1] { r[++nr] = $1 + 0; next }
  FILENAME == ARGV[2] { red[++nred] = $1 + 0; next }
  {
    # Linha com H(s*) = <v1> ... H(s0) = <v2>
    if (match($0, /H\(s\*\) = [+-]?[0-9]+\.[0-9]+/)) {
      s1 = substr($0, RSTART, RLENGTH)
      sub(/.*= /, "", s1)
      rest = substr($0, RSTART + RLENGTH)
      if (match(rest, /H\(s0\) = [+-]?[0-9]+\.[0-9]+/)) {
        s2 = substr(rest, RSTART, RLENGTH)
        sub(/.*= /, "", s2)
        hs[++nh] = s1 + 0
        h0[nh] = s2 + 0
      }
    }
  }
  END {
    if (nr == 0 || nred == 0 || nh == 0) {
      print "DOD_FAIL series_vazias"
      exit 1
    }
    sr = warmup_skip(nr)
    min_r = 999999
    for (i = sr + 1; i <= nr; i++) {
      if (r[i] < min_r) min_r = r[i]
    }
    sred = warmup_skip(nred)
    max_red = -999999
    for (i = sred + 1; i <= nred; i++) {
      if (red[i] > max_red) max_red = red[i]
    }
    sh = warmup_skip(nh)
    h_ok = 1
    worst_delta = -999999
    for (i = sh + 1; i <= nh; i++) {
      d = hs[i] - h0[i]
      if (d > worst_delta) worst_delta = d
      if (!(hs[i] < h0[i])) h_ok = 0
    }
    ok = (min_r > 0.95) && (max_red < 0) && h_ok
    printf "%s min_r=%.4f (n=%d,skip=%d) max_reducao=%.4f worst_dH=%.5f last_H(s*)=%.5f last_H(s0)=%.5f\n",
      (ok ? "DOD_OK" : "DOD_FAIL"), min_r, nr, sr, max_red, worst_delta, hs[nh], h0[nh]
  }
' <(printf '%s\n' "$R_VALS") <(printf '%s\n' "$RED_VALS") <(printf '%s\n' "$H_LINES"))"

echo "$veredito"
[[ "$veredito" == DOD_OK* ]] || exit 1

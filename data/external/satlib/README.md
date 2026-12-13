# Corpus externo SATLIB (`uf20-91`)

Instâncias públicas do **SATLIB** (`uf20-91`: 20 variáveis, 91 cláusulas),
baixadas em 2026-12-09 de
<https://github.com/mitchellh/go-sat/tree/master/testdata/satlib/sat-uniform-20-91>.
São benchmark de pesquisa, mantidas aqui para reprodutibilidade offline do
`examples/dimacs_bench.rs`. Fonte original: <https://www.cs.ubc.ca/~hoos/SATLIB/>.

| Arquivo | SHA-256 |
|---|---|
| `uf20-01.cnf` | `9a325afb83d32a9c16c6222373ddd84ae32325dabd150c163dcaca58ae7e975b` |
| `uf20-02.cnf` | `2b3686b6fed207b5223a0d20b2c6f646d70107660b6c1844f63e1905f6ad4984` |
| `uf20-03.cnf` | `23bbf1dba20738f0b09cd18199d261e0cdf23e904e808264c7d61a16d3234f62` |
| `uf20-04.cnf` | `9a4d4e8bb36e37f27472f3c4273e194b7926eacd74ffb7f0a973a6265e924841` |
| `uf20-05.cnf` | `e650a4e9ef5f0d5ab09e337a064c716ed0bbcb13d54e509d9512d0089e25b0b5` |

Todas são satisfatíveis por construção do benchmark; o caminho UNSAT é coberto
pelas fixtures internas do módulo `quasi_qi::dimacs`.

`uf20-06.cnf` … `uf20-09.cnf` foram adicionados depois; o manifesto completo (9
arquivos) está em `SHA256SUMS`. Para o E1 externo usa-se o pacote oficial
`uf20-91.tar.gz` (1.000 instâncias) do SATLIB, extraído em `target/`.

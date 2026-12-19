# Biblioteca de conhecimento nsgdb (AETHER)

O `neural-sgdb` continua com **1 writer por ficheiro**. Várias IDEs no mesmo
`memory.db` falham com `already locked`. A biblioteca do projeto usa um
gateway HTTP local como único writer; Cursor, OpenCode e a CLI entram como
clientes.

HTTP MCP nativo ainda não existe no `mcp_server` (auditoria F-5). O gateway
em `tools/nsgdb_http_gateway.py` só multiplexa JSON-RPC stdio → `POST /mcp`.

## Arranjo

| Peça | Papel |
|---|---|
| `<AETHER_ROOT>\.nsgdb\memory.db` | DB de conhecimento do AETHER |
| `python tools/nsgdb_http_gateway.py` | único processo que abre esse DB |
| `http://127.0.0.1:8090/mcp` | endpoint MCP para clientes |
| `tools/nsgdb_mcp_stdio_proxy.py` | ponte stdio→HTTP para IDEs |
| `neural-sgdb\.nsgdb\memory.db` | DB do repo neural-sgdb / OpenCode global; outro ficheiro |

Dois DBs distintos **não** partilham o mesmo `FileStorage`. Sync entre eles,
se um dia for preciso, é p2p (`telepathy_two_db`), não abrir o mesmo path.

## Subir

```powershell
cd <AETHER_ROOT>
powershell -NoProfile -File tools\nsgdb_http_gateway.ps1
powershell -NoProfile -File tools\nsgdb_http_gateway.ps1 -Status
```

O proxy stdio sobe o gateway se `:8090` estiver fora.

## O que cada cliente configura

**Cursor (workspace AETHER)** — `.cursor/mcp.json` aponta ao proxy stdio
(não abre o DB). Recarregar MCP depois de mudar o ficheiro.

**Cursor global** (`~\.cursor\mcp.json`) — hoje ainda aponta ao DB
partilhado do neural-sgdb. O gestor deve alinhar ao proxy ou ao URL HTTP
quando quiser a biblioteca AETHER fora deste workspace. Não misturar os dois
DBs no mesmo path.

**OpenCode no AETHER** — `.opencode/opencode.json` usa o proxy. O OpenCode
global continua no DB do neural-sgdb (`pool: true`); isso não bloqueia o DB
dedicado do AETHER.

**AETHER CLI** — com o gateway no ar, `scripts/mcp-server.ps1` encaminha ao
proxy se `NEURAL_SGDB_DB` for o DB dedicado. Sem gateway, volta ao stdio
directo. Para forçar HTTP: `aether-sgdb doctor --url http://127.0.0.1:8090/mcp`.
Trocar `AETHER_SGDB_URL` no `.env` pede HITL.

**Outras IDEs** — MCP HTTP `url=http://127.0.0.1:8090/mcp` ou o proxy stdio.
Nunca lançar `mcp_server.exe` no mesmo `memory.db` do gateway.

## Prova concorrente

```powershell
$bin = ".\target\release\aether-sgdb.exe"
$url = "http://127.0.0.1:8090/mcp"
Start-Job { & $using:bin context "lock" --url $using:url --json }
Start-Job { & $using:bin context "writer" --url $using:url --json }
Get-Job | Wait-Job | Receive-Job
```

Os dois devem sair 0, sem `already locked`.

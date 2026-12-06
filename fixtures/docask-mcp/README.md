# DocAsk MCP smoke fixtures

Small, repeatable checks for BotAsk ↔ DocAsk (phase 2).

## Prerequisites

1. DocAsk running with Settings › โปรแกรมอื่น › access on
2. At least one **local** service indexed (create “Demo” with a short `.md` if needed)
3. `GET http://127.0.0.1:8790/health` → `ready: true`

## Cases

| Id | Prompt / call | Expect |
|----|----------------|--------|
| `list` | MCP `list_services` | `ok` + services array; shared services may appear with `shared: true` and real local `documents` counts when this PC has an index |
| `search` | `search_docs` service=Demo q=`ทดสอบ` | `passages` length ≥ 0 (non-error) |
| `ask-clear` | `ask_docs` with a precise question about indexed text | `needsUser` false + non-empty `answer` + optional `citations` |
| `ask-clarify` | `ask_docs` with ambiguous q e.g. `สิทธิลา` | either a normal answer **or** `needsUser: true` + `clarifyQuestion`; if needsUser, `answer_clarify` with a choice completes |
| `write-shared` | `save_knowledge` on a shared service | `UNSUPPORTED_SERVICE` / write blocked |
| `write-local` | `save_knowledge` on a local service (write on) | note path returned; DocAsk starts reindex (GUI must be running) |

## Curl examples

```powershell
# health
curl -s http://127.0.0.1:8790/health

# tools/call list_services (JSON-RPC shape used by BotAsk MCP)
curl -s -X POST http://127.0.0.1:8790/mcp -H "content-type: application/json" -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"list_services\",\"arguments\":{}}}"
```

See also `E:\botask V2\botask\DOCASK-MCP.md` smoke checklist.

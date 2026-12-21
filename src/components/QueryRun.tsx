// "รันกับ <ฐานข้อมูล>" under a SQL block: check the query, let the user run it where the database is
// reachable, and bring the result back. DocAsk itself connects to nothing.
import { createContext, useContext, useState } from "react";
import { Check, Copy, Database as DbIcon, FileUp, Sparkles } from "lucide-react";
import { api } from "../lib/api";
import type { AskRequest, Database, ExportFormat, QueryTable } from "../lib/types";
import { DATABASE_KINDS } from "./DatabasesPanel";

export const QueryContext = createContext<{
  serviceId: string;
  database: Database;
  busy: boolean;
  ask: (question: string, extra?: Partial<AskRequest>) => void;
} | null>(null);

const SHOWN_ROWS = 200;
const msgOf = (e: unknown) => (e as { message?: string }).message ?? String(e);

/** The export code reads Markdown tables, so a result is handed to it as one. */
function toMarkdown(t: QueryTable): string {
  const cell = (s: string) => s.replace(/\r?\n/g, " ").replace(/\|/g, "\\|") || " ";
  const row = (r: string[]) => `| ${r.map(cell).join(" | ")} |`;
  return [row(t.columns), `|${t.columns.map(() => " --- |").join("")}`, ...t.rows.map(row)].join("\n");
}

export function QueryRun({ sql }: { sql: string }) {
  const ctx = useContext(QueryContext);
  const [open, setOpen] = useState(false);
  if (!ctx) return null;
  if (!open) {
    return (
      <button type="button" className="btn query-open" onClick={() => setOpen(true)}>
        <DbIcon size={14} strokeWidth={2} aria-hidden="true" /> รันกับ {ctx.database.name}
      </button>
    );
  }
  // a different database is a different run: never show one database's rows under another's name
  return <QueryPanel key={ctx.database.id} sql={sql} onClose={() => setOpen(false)} />;
}

function QueryPanel({ sql, onClose }: { sql: string; onClose: () => void }) {
  const { serviceId, database, busy, ask } = useContext(QueryContext)!;
  const [draft, setDraft] = useState(sql);
  const [ready, setReady] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [text, setText] = useState("");
  const [table, setTable] = useState<QueryTable | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const kind = DATABASE_KINDS.find((k) => k.id === database.kind)?.label ?? database.kind;

  const attempt = async (f: () => Promise<void>) => {
    setError(null);
    try { await f(); } catch (e) { setError(msgOf(e)); }
  };
  const copy = async (s: string) => {
    await navigator.clipboard.writeText(s);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  const prepare = () => attempt(async () => {
    const out = await api.prepareQuery(serviceId, database.id, draft);
    setReady(out);
    setTable(null);
    setText("");
    await copy(out).catch(() => {}); // the text is on screen with its own copy button
  });
  const read = (s: string) => attempt(async () => setTable(await api.parseQueryResult(serviceId, database.id, s)));
  const save = (format: ExportFormat) => attempt(async () => {
    if (!table) return;
    const path = await api.exportAnswer(toMarkdown(table), format, `${database.name} ผลลัพธ์`.replace(/[\\/:*?"<>|]/g, " "));
    if (path) { setSaved(true); setTimeout(() => setSaved(false), 2500); }
  });
  const block = `\`\`\`sql\n${draft.trim()}\n\`\`\``;

  return (
    <div className="query-panel" role="group" aria-label={`รันกับ ${database.name}`}>
      <div className="query-head">
        <span><DbIcon size={14} strokeWidth={2} aria-hidden="true" /> <strong>{database.name}</strong> · {kind}</span>
        <button type="button" className="btn btn-ghost" onClick={onClose}>ปิด</button>
      </div>

      <label className="query-step">
        <span>1. ตรวจ SQL และแก้ค่าที่ต้องแทน</span>
        <textarea className="textarea mono" rows={Math.min(12, draft.split("\n").length + 1)} spellCheck={false} value={draft}
          onChange={(e) => { setDraft(e.target.value); setReady(null); setTable(null); }} />
      </label>
      {!ready && (
        <button type="button" className="btn btn-primary" onClick={prepare}><Copy size={14} strokeWidth={2} aria-hidden="true" /> ตรวจและคัดลอก SQL</button>
      )}

      {ready && (
        <>
          <div className="query-step">
            <span>2. รันในเครื่องที่เข้าถึงฐานข้อมูลได้ (เช่น ใน RDP) แล้วคัดลอกผลพร้อมชื่อคอลัมน์</span>
            <pre>{ready}</pre>
            <button type="button" className="btn" onClick={() => attempt(() => copy(ready))}>
              {copied ? <Check size={14} strokeWidth={2} aria-hidden="true" /> : <Copy size={14} strokeWidth={2} aria-hidden="true" />} {copied ? "คัดลอกแล้ว" : "คัดลอกอีกครั้ง"}
            </button>
          </div>
          {!table && (
            <div className="query-step">
              <label htmlFor={`res-${database.id}`}>3. วางผลที่นี่ หรือเลือกไฟล์ CSV</label>
              <textarea id={`res-${database.id}`} className="textarea mono" rows={4} spellCheck={false} value={text} onChange={(e) => setText(e.target.value)} />
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button type="button" className="btn btn-primary" disabled={!text.trim()} onClick={() => read(text)}>แสดงผล</button>
                <label className="btn" style={{ cursor: "pointer" }}>
                  <FileUp size={14} strokeWidth={2} aria-hidden="true" /> เลือกไฟล์ CSV
                  <input type="file" accept=".csv,.tsv,.txt" className="sr-only" onChange={async (e) => {
                    const f = e.target.files?.[0];
                    e.target.value = "";
                    if (f) await read(await f.text());
                  }} />
                </label>
              </div>
            </div>
          )}
        </>
      )}

      {table?.error && (
        <div className="query-step">
          <div className="err-box" style={{ whiteSpace: "pre-wrap" }}>{table.error}</div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button type="button" className="btn btn-primary" disabled={busy}
              onClick={() => ask(`SQL นี้รันกับ ${kind} แล้วเกิดข้อผิดพลาด ช่วยแก้ให้ถูกต้อง\n${block}\nข้อผิดพลาด:\n${table.error}`)}>
              <Sparkles size={14} strokeWidth={2} aria-hidden="true" /> ให้ AI แก้ SQL
            </button>
            <button type="button" className="btn" onClick={() => setTable(null)}>วางผลใหม่</button>
          </div>
        </div>
      )}

      {table && !table.error && (
        <div className="query-step">
          <span role="status">
            ได้ {table.rows.length.toLocaleString()} แถว
            {table.truncated && " (ถูกตัดตามจำนวนสูงสุด)"}
            {!table.truncated && table.rows.length >= database.maxRows && " — ครบจำนวนสูงสุดพอดี อาจมีมากกว่านี้"}
            {table.rows.length > SHOWN_ROWS && ` · แสดง ${SHOWN_ROWS} แถวแรก`}
          </span>
          <div className="md-table query-table" role="region" aria-label="ผลลัพธ์" tabIndex={0}>
            <table>
              <thead><tr>{table.columns.map((c, i) => <th key={i}>{c}</th>)}</tr></thead>
              <tbody>{table.rows.slice(0, SHOWN_ROWS).map((r, i) => <tr key={i}>{r.map((c, j) => <td key={j}>{c}</td>)}</tr>)}</tbody>
            </table>
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
            {database.sendToAi && (
              <button type="button" className="btn btn-primary" disabled={busy}
                onClick={() => ask(`สรุปผลจาก ${database.name} (${table.rows.length} แถว)\n${block}`, { queryResult: { databaseId: database.id, sql: draft, table } })}>
                <Sparkles size={14} strokeWidth={2} aria-hidden="true" /> ให้ AI สรุป
              </button>
            )}
            <button type="button" className="btn" onClick={() => save("xlsx")}>บันทึก Excel</button>
            <button type="button" className="btn" onClick={() => save("csv")}>บันทึก CSV</button>
            <button type="button" className="btn" onClick={() => setTable(null)}>วางผลใหม่</button>
            {saved && <span className="muted">บันทึกแล้ว ✓</span>}
          </div>
          <span className="field-hint">
            {database.sendToAi ? "กด \"ให้ AI สรุป\" จะส่งไม่เกิน 100 แถวให้โมเดล และคำตอบจะถูกเก็บในแชต" : "ผลอยู่ในเครื่องนี้และหายเมื่อปิดแชต · เปิดให้ AI อ่านได้ในตั้งค่า service"}
          </span>
        </div>
      )}
      {error && <div className="err-box" role="alert">{error}</div>}
    </div>
  );
}

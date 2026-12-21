// Pieces shared by the Setup Wizard and Settings: API key field, model list, test table.
import { useEffect, useState } from "react";
import { Check, Download, RefreshCw, X } from "lucide-react";
import { api } from "../lib/api";
import type { ModelConfig, TestResult } from "../lib/types";
import { Switch } from "./ui";

export function keyFormatError(key: string, provider: string = "gosoft"): string | null {
  const k = key.trim();
  if (!k) return "กรุณาใส่ API Key";
  if (/\s/.test(k)) return "Key ต้องไม่มีช่องว่าง";
  switch (provider) {
    case "gosoft":
    case "openai":
      if (!k.startsWith("sk-")) return "Key ต้องขึ้นต้นด้วย sk-";
      if (k.length < 12) return "Key สั้นเกินไป";
      return null;
    case "anthropic":
      if (!k.startsWith("sk-ant-") && !k.startsWith("sk-")) return "Key Anthropic มักขึ้นต้นด้วย sk-ant-";
      if (k.length < 12) return "Key สั้นเกินไป";
      return null;
    case "google":
      if (k.length < 20) return "Key สั้นเกินไป";
      return null;
    case "xai":
    case "cloudflare":
    case "trustedrouter":
    case "privatemode":
    case "openai-compatible":
      if (k.length < 8) return "Key สั้นเกินไป";
      return null;
    default:
      if (k.length < 8) return "Key สั้นเกินไป";
      return null;
  }
}

export function ApiKeyField({
  value,
  onChange,
  savedLast4,
  provider = "gosoft",
}: {
  value: string;
  onChange: (v: string) => void;
  savedLast4: string | null;
  provider?: string;
}) {
  const [show, setShow] = useState(false);
  const err = value ? keyFormatError(value, provider) : null;
  const skStyle = provider === "gosoft" || provider === "openai" || provider === "anthropic";
  const placeholderFresh =
    provider === "anthropic" ? "sk-ant-..." :
    provider === "google" ? "AIza..." :
    skStyle ? "sk-..." :
    "API key";
  return (
    <div className="field">
      <label htmlFor="apikey">API Key</label>
      <div style={{ display: "flex", gap: 8 }}>
        <input
          id="apikey"
          className="input mono"
          type={show ? "text" : "password"}
          autoComplete="off"
          spellCheck={false}
          value={value}
          placeholder={
            savedLast4
              ? `${skStyle ? (provider === "anthropic" ? "sk-ant-" : "sk-") : ""}•••••••• ${savedLast4} (บันทึกแล้ว)`
              : placeholderFresh
          }
          onChange={(e) => onChange(e.target.value)}
          onCopy={(e) => e.preventDefault()}
          onCut={(e) => e.preventDefault()}
          style={{ minHeight: 44, borderRadius: 12, flex: 1, minWidth: 0 }}
          aria-invalid={!!err}
          aria-describedby="apikey-hint"
        />
        <button type="button" className="btn btn-lg" style={{ fontWeight: 500 }} onClick={() => setShow((v) => !v)} aria-pressed={show}>
          {show ? "ซ่อน" : "แสดง"}
        </button>
      </div>
      <span id="apikey-hint" style={{ fontSize: 12 }} className={value && !err ? "ok-text" : undefined}>
        {!value ? (
          <span className="muted">
            {savedLast4
              ? "เว้นว่างไว้เพื่อใช้ Key เดิม"
              : skStyle
                ? "รูปแบบ: ขึ้นต้นด้วย sk- และไม่มีช่องว่าง"
                : "ใส่ API key ของ endpoint นี้"}
          </span>
        ) : err ? (
          <span style={{ color: "var(--err-text)" }}>{err}</span>
        ) : (
          "✓ รูปแบบถูกต้อง"
        )}
      </span>
    </div>
  );
}

export function SecurityNotes({ provider = "gosoft" }: { provider?: string }) {
  return (
    <>
      <div className="warn-box">
        <strong>ความปลอดภัย:</strong>{" "}
        {provider === "gosoft"
          ? "ใช้ Virtual Key รายบุคคลเท่านั้น ห้ามใช้ LiteLLM Master Key และห้ามส่ง Screenshot ที่เห็น Key"
          : "ห้ามแชร์ API key หรือส่ง Screenshot ที่เห็น Key"}
      </div>
      <span style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.6 }}>
        Key จะถูกเก็บใน Windows Credential Manager ไม่เขียนลงไฟล์หรือ log
      </span>
    </>
  );
}

/** Every model the connected provider has, each with a switch. Search and bulk switches for long lists. */
export function ModelList({
  models,
  onChange,
  onReload,
}: {
  models: ModelConfig[];
  onChange: (m: ModelConfig[]) => void;
  /** Load the list from the provider again. */
  onReload?: () => Promise<void>;
}) {
  const [importing, setImporting] = useState(false);
  const [loading, setLoading] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [newId, setNewId] = useState("");
  const q = query.trim().toLowerCase();
  const shown = q ? models.filter((m) => `${m.id} ${m.name}`.toLowerCase().includes(q)) : models;
  const isOn = (m: ModelConfig) => m.enabled && !m.hidden;
  const onCount = models.filter(isOn).length;
  // switching on also brings back a model hidden by a failed test
  const turn = (ids: Set<string>, on: boolean) =>
    onChange(models.map((m) => (ids.has(m.id) ? { ...m, enabled: on, hidden: on ? false : m.hidden } : m)));
  const add = () => {
    const id = newId.trim();
    if (!id) return;
    if (models.some((m) => m.id === id)) { setMsg(`มี ${id} อยู่แล้ว`); return; }
    onChange([...models, {
      id, name: id, url: "", toolCalling: true, vision: false, thinking: false, contextWindow: 128_000, maxOutputTokens: 16_384,
      supportsReasoningEffort: [], reasoningEffortFormat: "chat-completions", enabled: true, hidden: false, manual: true,
    }]);
    setNewId("");
    setMsg(null);
  };
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 10 }}>
        <span style={{ fontSize: 13 }} role="status">เปิดใช้ {onCount} จาก {models.length} โมเดล</span>
        <span style={{ flex: 1 }} />
        <button type="button" className="btn" disabled={!shown.length} onClick={() => turn(new Set(shown.map((m) => m.id)), true)}>{q ? "เปิดที่ค้นเจอ" : "เปิดทั้งหมด"}</button>
        <button type="button" className="btn" disabled={!shown.length} onClick={() => turn(new Set(shown.map((m) => m.id)), false)}>{q ? "ปิดที่ค้นเจอ" : "ปิดทั้งหมด"}</button>
        {onReload && (
          <button type="button" className="btn" disabled={loading} onClick={async () => {
            setLoading(true);
            setMsg(null);
            try { await onReload(); } catch (e) { setMsg((e as { message: string }).message); } finally { setLoading(false); }
          }}>
            <RefreshCw size={16} strokeWidth={1.8} aria-hidden="true" /> {loading ? "กำลังโหลด…" : "โหลดรายชื่อใหม่"}
          </button>
        )}
      </div>
      {models.length > 10 && (
        <input className="input" type="search" aria-label="ค้นชื่อโมเดล" placeholder="ค้นชื่อโมเดล" value={query} onChange={(e) => setQuery(e.target.value)} />
      )}
      <div className="list-card" style={{ maxHeight: 420, overflowY: "auto" }}>
        {shown.length === 0 && (
          <div className="list-row"><span className="muted">{models.length ? "ไม่พบโมเดลที่ค้น" : "ยังไม่มีโมเดล — เชื่อมต่อ Provider แล้วกดโหลดรายชื่อใหม่"}</span></div>
        )}
        {shown.map((m) => (
          <div className="list-row" key={m.id} style={{ padding: "10px 14px" }}>
            <div className="l" style={{ flex: 1, minWidth: 0 }}>
              <span className="t mono" style={{ wordBreak: "break-all" }}>
                {m.name || m.id}
                {m.hidden && m.enabled && <span style={{ fontFamily: "var(--font)", fontSize: 11, color: "var(--err-text)", marginLeft: 8 }}>ปิดไว้ (ทดสอบไม่ผ่าน)</span>}
                {m.manual && <span className="muted" style={{ fontFamily: "var(--font)", fontSize: 11, marginLeft: 8 }}>เพิ่มเอง</span>}
              </span>
              <span className="d">
                context {m.contextWindow.toLocaleString()} · max output {m.maxOutputTokens.toLocaleString()}
                {m.supportsReasoningEffort.length > 0 && ` · effort ${m.supportsReasoningEffort.join("/")}`}
              </span>
            </div>
            {m.manual && (
              <button type="button" className="btn btn-ghost" aria-label={`เอา ${m.id} ออก`} onClick={() => onChange(models.filter((x) => x.id !== m.id))}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
            )}
            <Switch checked={isOn(m)} label={`เปิดใช้ ${m.name || m.id}`} onChange={(v) => turn(new Set([m.id]), v)} />
          </div>
        ))}
      </div>
      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 10 }}>
        <input
          className="input mono" style={{ flex: "1 1 200px" }} aria-label="เพิ่มโมเดลเอง" placeholder="เพิ่ม model id เอง (ถ้าไม่มีในรายชื่อ)"
          value={newId} spellCheck={false} onChange={(e) => setNewId(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(); } }}
        />
        <button type="button" className="btn" disabled={!newId.trim()} onClick={add}>เพิ่ม</button>
        <button
          type="button"
          className="btn"
          disabled={importing}
          title="เลือกไฟล์ chatLanguageModels.json"
          onClick={async () => {
            const p = await api.pickJson();
            if (!p) return;
            setImporting(true);
            setMsg(null);
            try {
              const imported = await api.importVsCodeModels(p);
              onChange(imported);
              setMsg(`นำเข้า ${imported.length} โมเดลจาก VS Code แล้ว (ไม่ได้อ่าน apiKey)`);
            } catch (e) {
              setMsg((e as { message: string }).message);
            } finally {
              setImporting(false);
            }
          }}
        >
          <Download size={16} strokeWidth={1.8} aria-hidden="true" /> นำเข้าจาก VS Code
        </button>
      </div>
      {msg && <span style={{ fontSize: 12 }} role="status">{msg}</span>}
      <span style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.6 }}>
        รายชื่อมาจาก Provider ที่เชื่อมต่อ · ค่า context / max output เป็นค่าประมาณ ความสามารถจริงอาจต่างไป
      </span>
    </div>
  );
}

/** Runs the "Reply exactly: GOSOFT LITELLM OK" test and renders one row per model. */
export function useModelTest() {
  const [results, setResults] = useState<Record<string, TestResult>>({});
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const off = api.on("gateway-test-result", (r) => setResults((cur) => ({ ...cur, [r.model]: r })));
    return () => { off.then((f) => f()); };
  }, []);
  const run = async () => {
    setResults({});
    setError(null);
    setRunning(true);
    try {
      const all = await api.testModels();
      setResults(Object.fromEntries(all.map((r) => [r.model, r])));
      return all;
    } catch (e) {
      setError((e as { message: string }).message);
      return [];
    } finally {
      setRunning(false);
    }
  };
  return { results, running, error, run };
}

export function TestTable({ models, results, running }: { models: ModelConfig[]; results: Record<string, TestResult>; running: boolean }) {
  const list = models.filter((m) => m.enabled);
  return (
    <div className="list-card" role="table" aria-label="ผลทดสอบโมเดล" aria-busy={running}>
      {list.map((m) => {
        const r = results[m.id];
        const cls = !r ? "" : r.ok ? "" : " fail";
        return (
          <div className={`test-row${cls}`} role="row" key={m.id}>
            <span role="cell" className={`test-icon ${!r ? "wait" : r.ok ? "ok" : "fail"}`} aria-label={!r ? (running ? "กำลังทดสอบ" : "ยังไม่ทดสอบ") : r.ok ? "ผ่าน" : "ไม่ผ่าน"}>
              {!r ? <span className="dot" style={{ background: "var(--muted)" }} /> : r.ok ? <Check size={12} strokeWidth={2.4} /> : <X size={12} strokeWidth={2.4} />}
            </span>
            <span role="cell" className="mono" style={{ width: 90, flex: "none" }}>{m.name}</span>
            <span role="cell" style={{ flex: 1, color: !r ? "var(--muted)" : r.ok ? "var(--muted)" : "var(--err-text)", minWidth: 0, wordBreak: "break-word" }}>
              {!r ? (running ? "กำลังทดสอบ…" : "—") : r.ok ? r.reply : `${r.status ? `${r.status} · ` : ""}${r.error}`}
            </span>
            {r?.ok && <span role="cell" className="muted">{(r.elapsedMs / 1000).toFixed(1)} วิ</span>}
          </div>
        );
      })}
    </div>
  );
}

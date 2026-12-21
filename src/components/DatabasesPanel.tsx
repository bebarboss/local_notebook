import { Plus, Trash2 } from "lucide-react";
import type { Database, DatabaseKind, ServiceDatabases } from "../lib/types";
import { Switch } from "./ui";

export const DATABASE_KINDS: { id: DatabaseKind; label: string }[] = [
  { id: "oracle", label: "Oracle" },
  { id: "sqlserver", label: "SQL Server" },
  { id: "postgres", label: "PostgreSQL" },
  { id: "mysql", label: "MySQL" },
];

/** Real databases of one service. Saved with the service, but only on this PC. */
export function DatabasesPanel({ value, onChange }: { value: ServiceDatabases; onChange: (v: ServiceDatabases) => void }) {
  const set = (i: number, patch: Partial<Database>) =>
    onChange({ ...value, items: value.items.map((d, j) => (j === i ? { ...d, ...patch } : d)) });
  return (
    <div className="field">
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
        <span className="field-label">ฐานข้อมูล (ข้อมูลจริง)</span>
        <Switch checked={value.enabled} label="เปิดใช้ฐานข้อมูลกับ service นี้" onChange={(enabled) => onChange({ ...value, enabled })} />
      </div>
      <span className="field-hint">
        AI เขียน SELECT ให้ แล้วคุณนำไปรันเองและวางผลกลับมา · ตั้งค่านี้อยู่ในเครื่องนี้เท่านั้น ไม่แชร์ให้ทีม · ใช้บัญชีฐานข้อมูลแบบอ่านอย่างเดียว
      </span>
      {value.enabled && (
        <>
          {value.items.map((d, i) => (
            <div key={d.id || `new-${i}`} className="db-card" role="group" aria-label={`ฐานข้อมูล ${d.name || i + 1}`}>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <input className="input" style={{ flex: "2 1 180px" }} aria-label="ชื่อฐานข้อมูล" placeholder="ชื่อ เช่น HRM PROD" maxLength={60} value={d.name} onChange={(e) => set(i, { name: e.target.value })} />
                <select className="select" style={{ flex: "1 1 130px" }} aria-label="ชนิดฐานข้อมูล" value={d.kind} onChange={(e) => set(i, { kind: e.target.value as DatabaseKind })}>
                  {DATABASE_KINDS.map((k) => <option key={k.id} value={k.id}>{k.label}</option>)}
                </select>
                <input className="input" style={{ flex: "0 1 110px" }} type="number" min={1} max={10000} aria-label="จำนวนแถวสูงสุด" title="จำนวนแถวสูงสุดต่อครั้ง" value={d.maxRows} onChange={(e) => set(i, { maxRows: Number(e.target.value) })} />
                <button type="button" className="icon-btn" aria-label={`ลบฐานข้อมูล ${d.name}`} onClick={() => onChange({ ...value, items: value.items.filter((_, j) => j !== i) })}>
                  <Trash2 size={16} strokeWidth={1.8} />
                </button>
              </div>
              <label style={{ display: "flex", alignItems: "center", gap: 10, fontSize: 13 }}>
                <Switch checked={d.sendToAi} label={`ส่งผลจาก ${d.name || "ฐานข้อมูลนี้"} ให้ AI อ่าน`} onChange={(sendToAi) => set(i, { sendToAi })} />
                <span>ให้ AI อ่านข้อมูลในผลลัพธ์{d.sendToAi ? " — ข้อมูลจะถูกส่งไปยังผู้ให้บริการโมเดล" : " (ปิดอยู่: ผลอยู่ในเครื่องนี้เท่านั้น)"}</span>
              </label>
            </div>
          ))}
          <button type="button" className="btn" style={{ alignSelf: "flex-start" }}
            onClick={() => onChange({ ...value, items: [...value.items, { id: "", name: "", kind: value.items[value.items.length - 1]?.kind ?? "oracle", sendToAi: false, maxRows: 1000 }] })}>
            <Plus size={16} strokeWidth={1.8} aria-hidden="true" /> เพิ่มฐานข้อมูล
          </button>
        </>
      )}
    </div>
  );
}

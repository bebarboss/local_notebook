import { useId } from "react";
import { Database as DbIcon, Plus, Trash2 } from "lucide-react";
import type { Database, DatabaseKind, ServiceDatabases } from "../lib/types";
import { Switch } from "./ui";

export const DATABASE_KINDS: { id: DatabaseKind; label: string }[] = [
  { id: "oracle", label: "Oracle" },
  { id: "sqlserver", label: "SQL Server" },
  { id: "postgres", label: "PostgreSQL" },
  { id: "mysql", label: "MySQL" },
];

/** Real databases of one service. Saved with the service's main save button, but kept on this PC
 *  only. Laid out like the other sections of the editor. */
export function DatabasesPanel({ value, onChange }: { value: ServiceDatabases; onChange: (v: ServiceDatabases) => void }) {
  const set = (i: number, patch: Partial<Database>) =>
    onChange({ ...value, items: value.items.map((d, j) => (j === i ? { ...d, ...patch } : d)) });
  const base = useId();
  const id = (s: string) => `${base}-${s}`;
  return (
    <div className="field">
      <span className="field-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <DbIcon size={14} strokeWidth={1.8} aria-hidden="true" /> ฐานข้อมูล (ข้อมูลจริง)
      </span>
      <div style={{ display: "flex", alignItems: "center", gap: 10, justifyContent: "space-between" }}>
        <span className="field-hint" style={{ margin: 0 }}>
          AI เขียน SELECT ให้ แล้วคุณคัดลอกไปรันในที่ที่เข้าถึงฐานข้อมูลได้ และนำผลกลับมาวาง · ตั้งค่านี้อยู่ในเครื่องนี้เท่านั้น ไม่แชร์ให้ทีม · ใช้บัญชีฐานข้อมูลแบบอ่านอย่างเดียว
        </span>
        <Switch checked={value.enabled} label="เปิดใช้ฐานข้อมูลกับ service นี้" onChange={(enabled) => onChange({ ...value, enabled })} />
      </div>

      {value.enabled && (
        <>
          {value.items.map((d, i) => {
            const k = (s: string) => id(`${i}-${s}`);
            return (
              <div key={d.id || `new-${i}`} className="db-card" role="group" aria-labelledby={k("head")}>
                <div className="db-card-head" id={k("head")}>
                  <DbIcon size={14} strokeWidth={1.8} aria-hidden="true" />
                  <span className="ellipsis" style={{ flex: 1 }}>{d.name || `ฐานข้อมูล ${i + 1}`}</span>
                  <button type="button" className="icon-btn" aria-label={`ลบฐานข้อมูล ${d.name || i + 1}`} onClick={() => onChange({ ...value, items: value.items.filter((_, j) => j !== i) })}>
                    <Trash2 size={16} strokeWidth={1.8} />
                  </button>
                </div>
                <div className="form-grid">
                  <div className="field">
                    <label htmlFor={k("name")}>ชื่อที่แสดง</label>
                    <input id={k("name")} className="input" placeholder="เช่น HRM PROD" maxLength={60} value={d.name} onChange={(e) => set(i, { name: e.target.value })} />
                  </div>
                  <div className="field">
                    <label htmlFor={k("kind")}>ชนิด</label>
                    <select id={k("kind")} className="select" value={d.kind} onChange={(e) => set(i, { kind: e.target.value as DatabaseKind })}>
                      {DATABASE_KINDS.map((x) => <option key={x.id} value={x.id}>{x.label}</option>)}
                    </select>
                  </div>
                  <div className="field">
                    <label htmlFor={k("rows")}>จำนวนแถวสูงสุด</label>
                    <input id={k("rows")} className="input" type="number" min={1} max={10000} value={d.maxRows} onChange={(e) => set(i, { maxRows: Number(e.target.value) })} />
                  </div>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 10, justifyContent: "space-between" }}>
                  <span className="field-hint" style={{ margin: 0 }}>
                    {d.sendToAi
                      ? "ให้ AI อ่านข้อมูลในผลลัพธ์ได้ (ไม่เกิน 100 แถว) — ข้อมูลจะถูกส่งไปยังผู้ให้บริการโมเดล"
                      : "AI เห็นแค่ชื่อคอลัมน์และจำนวนแถว ข้อมูลในผลลัพธ์อยู่ในเครื่องนี้เท่านั้น"}
                  </span>
                  <Switch checked={d.sendToAi} label={`ส่งผลจาก ${d.name || "ฐานข้อมูลนี้"} ให้ AI อ่าน`} onChange={(sendToAi) => set(i, { sendToAi })} />
                </div>
              </div>
            );
          })}

          <button type="button" className="btn" style={{ alignSelf: "flex-start" }}
            onClick={() => onChange({ ...value, items: [...value.items, { id: "", name: "", kind: value.items[value.items.length - 1]?.kind ?? "oracle", sendToAi: false, maxRows: 1000 }] })}>
            <Plus size={16} strokeWidth={1.8} aria-hidden="true" /> เพิ่มฐานข้อมูล
          </button>
        </>
      )}
    </div>
  );
}

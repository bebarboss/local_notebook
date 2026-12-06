import { useState } from "react";
import { api } from "../lib/api";
import type { GatewayInfo } from "../lib/types";

/**
 * BotAsk-style Claude plan sign-in: system browser + loopback OAuth → store plan token.
 * Never navigates the DocAsk webview (that caused "localhost refused to connect").
 */
export function ClaudePlanSignIn({
  onSignedIn,
}: {
  onSignedIn: (g: GatewayInfo) => void | Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const start = async () => {
    setBusy(true);
    setError(null);
    try {
      const g = await api.signInClaudePlan();
      await onSignedIn(g);
    } catch (e) {
      setError((e as { message: string }).message);
      try {
        await api.cancelClaudeSignIn();
      } catch {
        /* ignore */
      }
    } finally {
      setBusy(false);
    }
  };

  const cancel = async () => {
    try {
      await api.cancelClaudeSignIn();
    } catch {
      /* ignore */
    }
    setBusy(false);
    setError(null);
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      <button type="button" className="btn btn-lg btn-primary" disabled={busy} onClick={() => void start()}>
        {busy ? "รออนุมัติในเบราว์เซอร์…" : "เข้าสู่ระบบด้วย Claude plan"}
      </button>
      {busy && (
        <button type="button" className="btn" onClick={() => void cancel()}>
          ยกเลิก
        </button>
      )}
      <span className="field-hint" style={{ lineHeight: 1.5 }}>
        จะเปิดเบราว์เซอร์ของระบบ (Chrome/Edge) ให้เข้า Claude Pro / Max / Team / Enterprise แล้วอนุมัติ —
        ไม่เปิดในหน้าต่าง DocAsk
      </span>
      {error && (
        <div className="err-box" role="alert">
          {error}
        </div>
      )}
    </div>
  );
}

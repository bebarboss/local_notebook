import { useEffect, useState, type ReactNode } from "react";
import { RotateCcw } from "lucide-react";
import { api } from "../lib/api";
import type { GatewayInfo, ModelConfig, ProviderId, ProviderOption } from "../lib/types";
import { th } from "../i18n/th";
import { useApp } from "../state";
import { ApiKeyField, keyFormatError, ModelList, SecurityNotes, TestTable, useModelTest } from "../components/GatewayForms";
import { ProviderPicker } from "../components/ProviderPicker";
import { ClaudePlanSignIn } from "../components/ClaudePlanSignIn";
import { ErrorState, Logo, Skeleton } from "../components/ui";

const TITLES = ["ตั้งค่า Provider", "ใส่ API Key", "เลือกโมเดล", "ทดสอบการเชื่อมต่อ"];

function stepBlurb(step: number, provider: ProviderId): ReactNode {
  if (step === 1) {
    return "เลือกผู้ให้บริการ AI รายการเดียวกับ BotAsk (+ Gosoft) — Anthropic เข้าด้วย Claude plan ได้ หรือใส่ API key";
  }
  if (step === 2) {
    if (provider === "gosoft") return "ใช้ Virtual Key ที่ได้รับจาก Admin ตามคู่มือ Gosoft Agent Gateway";
    if (provider === "openai") return "ใช้ OpenAI API key จาก platform.openai.com";
    if (provider === "anthropic") return "เข้าสู่ระบบด้วย Claude plan (แนะนำ) หรือใส่ Anthropic API key";
    if (provider === "google") return "ใช้ Google AI Studio key จาก aistudio.google.com/apikey";
    if (provider === "xai") return "ใช้ xAI API key จาก console.x.ai";
    if (provider === "cloudflare") return "ใช้ API token ของ Cloudflare AI Gateway (ใส่ URL ที่มี account/gateway id ในขั้นก่อน)";
    if (provider === "trustedrouter") return "ใช้ TrustedRouter API key";
    if (provider === "privatemode") return "ใช้ Privatemode API key";
    return "ใส่ API key ของ endpoint ที่เลือก";
  }
  if (step === 3) {
    if (provider === "gosoft") return "โมเดลตามคู่มือ Gosoft — เปิด/ปิดได้ภายหลังใน ตั้งค่า";
    if (provider === "openai") return "โมเดลเริ่มต้นของ OpenAI — เปิด/ปิดหรือแก้ใน ตั้งค่า ได้ภายหลัง";
    return "โมเดลเริ่มต้นของ provider นี้ — แก้ชื่อโมเดลใน ตั้งค่า › โมเดล ได้ถ้า endpoint ใช้ id อื่น";
  }
  if (provider === "gosoft") {
    return <>ส่ง <code>Reply exactly: GOSOFT LITELLM OK</code> ไปยังแต่ละโมเดล</>;
  }
  return <>ส่ง <code>Reply exactly: DOCASK OK</code> ไปยังแต่ละโมเดล</>;
}

export default function SetupPage() {
  const app = useApp();
  const [step, setStep] = useState(1);
  const [gw, setGw] = useState<GatewayInfo | null>(null);
  const [providers, setProviders] = useState<ProviderOption[]>([]);
  const [provider, setProviderId] = useState<ProviderId>("gosoft");
  const [url, setUrl] = useState("");
  const [key, setKey] = useState("");
  const [models, setModels] = useState<ModelConfig[]>([]);
  const [name, setName] = useState(app.settings.userName);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const test = useModelTest();

  const selected = providers.find((p) => p.id === provider) ?? providers[0];

  const load = async () => {
    setError(null);
    try {
      const [g, m, list] = await Promise.all([
        api.getGateway(),
        api.listModels(),
        api.listProviders(),
      ]);
      setGw(g);
      setProviders(list);
      setProviderId(g.provider);
      setUrl(g.url);
      setModels(m);
    } catch (e) {
      setError((e as { message: string }).message);
    }
  };
  useEffect(() => {
    load();
  }, []);

  useEffect(() => {
    if (step === 4 && !test.running && Object.keys(test.results).length === 0) test.run();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  async function pickProvider(id: ProviderId) {
    setProviderId(id);
    const p = providers.find((x) => x.id === id);
    if (!p) return;
    if (p.urlLocked) {
      setUrl(p.defaultUrl);
    } else if (!url || url === "https://" || providers.some((x) => x.urlLocked && x.defaultUrl === url)) {
      setUrl(p.defaultUrl === "https://" ? "https://" : p.defaultUrl);
    }
  }

  const next = async () => {
    setError(null);
    setBusy(true);
    try {
      if (step === 1) {
        const p = providers.find((x) => x.id === provider);
        const nextUrl = url.trim();
        if (p && !p.urlLocked) {
          if (!/^(https:\/\/[^\s/]+|http:\/\/(127\.0\.0\.1|localhost)(:\d+)?)/i.test(nextUrl)) {
            throw { message: "URL ต้องเป็น https://… หรือ http://127.0.0.1 สำหรับ endpoint ในเครื่อง" };
          }
        }
        const g = await api.setProvider(provider, nextUrl);
        setGw(g);
        setUrl(g.url);
        setModels(await api.listModels());
        if (name.trim() !== app.settings.userName) {
          await app.updateSettings({ userName: name.trim() });
        }
      } else if (step === 2) {
        if (key) {
          const err = keyFormatError(key, provider);
          if (err) throw { message: err };
          setGw(await api.saveApiKey(key.trim()));
          setKey("");
        } else if (!gw?.hasKey) {
          throw { message: "กรุณาใส่ API Key" };
        }
        try {
          setModels(await api.refreshProviderModels());
        } catch {
          setModels(await api.listModels());
        }
      } else if (step === 3) {
        if (!models.some((m) => m.enabled)) throw { message: "เปิดอย่างน้อย 1 โมเดล" };
        setModels(await api.saveModels(models.map((m) => ({ ...m, hidden: false }))));
      }
      setStep((s) => s + 1);
    } catch (e) {
      setError((e as { message: string }).message);
    } finally {
      setBusy(false);
    }
  };

  const finish = async () => {
    await app.updateSettings({ setupDone: true, userName: name.trim() || app.settings.userName });
    await app.refreshModels();
    app.recheckGateway();
    app.go({ name: "newchat" });
  };

  return (
    <main className="setup" aria-label="ตั้งค่าครั้งแรก">
      <Logo size={18} />
      <div className="setup-card" style={{ maxWidth: step === 4 || step === 3 ? 640 : 560 }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <span className="step-label">ขั้นที่ {step} จาก 4</span>
          <h1 style={{ fontSize: 24, fontWeight: 700, lineHeight: 1.4 }}>{TITLES[step - 1]}</h1>
          <p className="muted" style={{ lineHeight: 1.7 }}>
            {stepBlurb(step, provider)}
          </p>
        </div>
        <div className="steps" aria-hidden="true">
          {[1, 2, 3, 4].map((i) => (
            <div key={i} className={i <= step ? "on" : ""} />
          ))}
        </div>

        {!gw && !error && (
          <>
            <Skeleton h={40} />
            <Skeleton h={40} />
          </>
        )}

        {gw && step === 1 && (
          <>
            <ProviderPicker providers={providers} selected={provider} onSelect={(id) => void pickProvider(id)} />
            <div className="field" style={{ marginTop: 12 }}>
              <label htmlFor="gw-url">Gateway URL</label>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  id="gw-url"
                  className="input mono"
                  value={url}
                  onChange={(e) => setUrl(e.target.value)}
                  spellCheck={false}
                  disabled={selected?.urlLocked}
                  style={{ flex: 1, minWidth: 0 }}
                />
                {selected?.urlLocked ? (
                  <button
                    type="button"
                    className="btn"
                    onClick={() => setUrl(selected.defaultUrl)}
                    disabled={url === selected.defaultUrl}
                  >
                    <RotateCcw size={14} strokeWidth={1.8} aria-hidden="true" />
                    คืนค่า
                  </button>
                ) : null}
              </div>
              <span className="field-hint">
                base API: <span className="mono">{url.replace(/\/+$/, "")}/v1</span>
                {provider === "gosoft" ? " · เข้าถึงได้เฉพาะตอนต่อ VPN บริษัท" : ""}
              </span>
            </div>
            <div className="field">
              <label htmlFor="user-name">ชื่อที่แสดงในแอป</label>
              <input
                id="user-name"
                className="input"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="เช่น ชื่อผู้ใช้ Windows"
              />
            </div>
          </>
        )}

        {gw && step === 2 && (
          <>
            <div className="kv">
              <div>
                <span className="k">Provider</span>
                <span>{gw.displayName}</span>
              </div>
              <div>
                <span className="k">API Type</span>
                <span>{gw.apiType}</span>
              </div>
            </div>
            {provider === "anthropic" && (
              <>
                <ClaudePlanSignIn
                  onSignedIn={async (g) => {
                    setGw(g);
                    setKey("");
                    setError(null);
                    try {
                      setModels(await api.refreshProviderModels());
                    } catch {
                      setModels(await api.listModels());
                    }
                    setStep(3);
                  }}
                />
                <div className="muted" style={{ fontSize: 13, textAlign: "center", margin: "4px 0" }}>
                  หรือใส่ API key
                </div>
              </>
            )}
            <ApiKeyField value={key} onChange={setKey} savedLast4={gw.keyLast4} provider={provider} />
            <SecurityNotes provider={provider} />
          </>
        )}

        {step === 3 && (
          <ModelList
            models={models}
            onChange={setModels}
            editableIds={provider !== "gosoft" && provider !== "openai"}
          />
        )}

        {step === 4 && (
          <>
            <TestTable models={models} results={test.results} running={test.running} />
            {test.error && <ErrorState message={test.error} />}
            <span style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.6 }}>
              โมเดลที่ไม่ผ่านจะถูกซ่อนไว้ก่อน
            </span>
          </>
        )}

        {error && (
          <div className="err-box" role="alert">
            {error}
          </div>
        )}

        {step < 4 ? (
          <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "flex-end", gap: 10 }}>
            {step > 1 && (
              <button
                className="btn btn-lg"
                onClick={() => {
                  setError(null);
                  setStep((s) => s - 1);
                }}
              >
                {th.back}
              </button>
            )}
            <button className="btn btn-lg btn-primary" onClick={next} disabled={busy || !gw}>
              {th.next}
            </button>
          </div>
        ) : (
          <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: 10 }}>
            <div style={{ display: "flex", gap: 10 }}>
              <button className="btn btn-lg" onClick={() => setStep(3)} disabled={test.running}>
                {th.back}
              </button>
              <button className="btn btn-lg" onClick={() => test.run()} disabled={test.running}>
                ทดสอบอีกครั้ง
              </button>
            </div>
            <button className="btn btn-lg btn-primary" onClick={finish} disabled={test.running}>
              {th.start}
            </button>
          </div>
        )}
      </div>
    </main>
  );
}

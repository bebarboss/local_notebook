import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./lib/api";
import type { AgentStep, AskRequest, CodeChange, CodePermissionRequest, GatewayStatus, Message, ModelConfig, PlanStep, Service, ServiceStats, Settings, Source, UserPromptRequest } from "./lib/types";

export type Page =
  | { name: "chat"; chatId: string; initial?: AskRequest }
  | { name: "newchat" }
  | { name: "general" }
  | { name: "code" }
  | { name: "services" }
  | { name: "settings"; section?: SettingsSection }
  | { name: "setup" };

/** Top-level workspace, like Claude desktop's Claude ↔ Claude Code switch. */
export type AppMode = "docs" | "chat" | "code";

export type SettingsSection = "gateway" | "usage" | "models" | "embedding" | "search" | "history" | "code" | "external" | "theme" | "startup" | "trouble" | "about";

/** An in-flight generation, kept at app level (keyed by chatId) so it survives page changes:
 * the background job keeps running and its events land here even when the chat page is unmounted. */
export interface Live {
  requestId: string;
  content: string;
  sources: Source[];
  searchQuery?: string;
  steps?: AgentStep[];
  changes?: CodeChange[];
  /** the coding turn's plan checklist, updated live */
  plan?: PlanStep[];
  /** a pending "allow reading this outside file?" prompt for this chat */
  permission?: CodePermissionRequest | null;
  /** docs/chat ask_user prompt awaiting the user's choice or typed reply */
  userPrompt?: UserPromptRequest | null;
  error: string | null;
  /** the saved assistant message, set once the turn finishes */
  done?: Message;
}

interface Ctx {
  ready: boolean;
  loadError: string | null;
  settings: Settings;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  services: Service[];
  stats: Record<string, ServiceStats>;
  refreshServices: () => Promise<void>;
  models: ModelConfig[];
  refreshModels: () => Promise<void>;
  gateway: GatewayStatus;
  recheckGateway: () => Promise<void>;
  page: Page;
  go: (p: Page) => void;
  /** which top-level workspace the sidebar shows (docs ↔ general chat) */
  appMode: AppMode;
  setAppMode: (m: AppMode) => void;
  /** service shown in the sidebar (selected list) */
  activeServiceId: string | null;
  setActiveServiceId: (id: string | null) => void;
  chatsVersion: number;
  bumpChats: () => void;
  /** in-flight generations by chatId — survive navigating between pages */
  live: Record<string, Live>;
  startLive: (chatId: string, requestId: string) => void;
  failLive: (chatId: string, message: string) => void;
  clearLive: (chatId: string) => void;
  /** answer an "allow reading this outside file?" prompt from the coding agent */
  answerPermission: (chatId: string, requestId: string, allow: boolean) => void;
  /** answer an ask_user prompt (empty answer = skip) */
  answerPrompt: (chatId: string, requestId: string, answer: string) => void;
  toast: (msg: string) => void;
  reload: () => Promise<void>;
}

const AppCtx = createContext<Ctx | null>(null);

export const DEFAULT_SETTINGS: Settings = {
  theme: "system",
  userName: "",
  setupDone: false,
  historyTurns: 6,
  autoDeleteDays: 0,
  topK: 5,
  threshold: 0.3,
  chunkSize: 1000,
  chunkOverlap: 150,
  embeddingModel: "bge-m3",
  teamServer: false,
  lastServiceId: null,
  updateUrl: "",
  autoCheckUpdate: true,
  ocrEnabled: true,
  keepImages: true,
  rerank: true,
  hybrid: true,
  indexLoad: "normal",
  font: "looped",
  textSize: "m",
  startHidden: true,
  knowledgeDupCheck: true,
  knowledgeDupThreshold: 0.85,
  codeCommands: [],
  externalMcp: false,
  externalMcpWrite: false,
};

export function AppProvider({ children }: { children: ReactNode }) {
  const [ready, setReady] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [services, setServices] = useState<Service[]>([]);
  const [stats, setStats] = useState<Record<string, ServiceStats>>({});
  const [models, setModels] = useState<ModelConfig[]>([]);
  const [gateway, setGateway] = useState<GatewayStatus>({ state: "unknown", message: null, checkedAt: 0 });
  const [page, setPage] = useState<Page>({ name: "newchat" });
  const [appMode, setAppModeState] = useState<AppMode>(() => (readAppMode()));
  const [activeServiceId, setActiveServiceId] = useState<string | null>(null);
  const setAppMode = useCallback((m: AppMode) => {
    setAppModeState(m);
    try { localStorage.setItem("appMode", m); } catch { /* private mode */ }
  }, []);
  const [chatsVersion, setChatsVersion] = useState(0);
  const [live, setLive] = useState<Record<string, Live>>({});
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const toastTimer = useRef<number>();

  const startLive = useCallback((chatId: string, requestId: string) => {
    setLive((prev) => ({ ...prev, [chatId]: { requestId, content: "", sources: [], error: null } }));
  }, []);
  const failLive = useCallback((chatId: string, message: string) => {
    setLive((prev) => ({ ...prev, [chatId]: { ...(prev[chatId] ?? { requestId: "", content: "", sources: [] }), error: message, done: undefined } }));
  }, []);
  const clearLive = useCallback((chatId: string) => {
    setLive((prev) => { if (!(chatId in prev)) return prev; const n = { ...prev }; delete n[chatId]; return n; });
  }, []);
  const answerPermission = useCallback((chatId: string, requestId: string, allow: boolean) => {
    api.resolveCodePermission(requestId, allow).catch(() => {});
    setLive((prev) => { const cur = prev[chatId]; return cur ? { ...prev, [chatId]: { ...cur, permission: null } } : prev; });
  }, []);
  const answerPrompt = useCallback((chatId: string, requestId: string, answer: string) => {
    api.resolveUserPrompt(requestId, answer).catch(() => {});
    setLive((prev) => { const cur = prev[chatId]; return cur ? { ...prev, [chatId]: { ...cur, userPrompt: null } } : prev; });
  }, []);

  const refreshServices = useCallback(async () => {
    const [svcs, st] = await Promise.all([api.listServices(), api.serviceStats()]);
    setServices(svcs);
    setStats(Object.fromEntries(st.map((s) => [s.serviceId, s])));
  }, []);

  const refreshModels = useCallback(async () => setModels(await api.listModels()), []);

  const recheckGateway = useCallback(async () => {
    try {
      setGateway(await api.checkGateway());
    } catch (e) {
      setGateway({ state: "error", message: String((e as { message?: string }).message ?? e), checkedAt: Date.now() });
    }
  }, []);

  const reload = useCallback(async () => {
    setLoadError(null);
    try {
      const s = await api.getSettings();
      setSettings(s);
      await Promise.all([refreshServices(), refreshModels()]);
      setActiveServiceId((cur) => cur ?? s.lastServiceId);
      setPage(s.setupDone ? initialPage() : { name: "setup" });
      setReady(true);
      if (s.setupDone) recheckGateway();
    } catch (e) {
      setLoadError(String((e as { message?: string }).message ?? e));
    }
  }, [refreshServices, refreshModels, recheckGateway]);

  useEffect(() => {
    reload();
  }, [reload]);

  // theme
  useEffect(() => {
    document.documentElement.dataset.theme = settings.theme;
  }, [settings.theme]);
  useEffect(() => {
    document.documentElement.dataset.font = settings.font;
    document.documentElement.dataset.size = settings.textSize;
  }, [settings.font, settings.textSize]);

  // live events
  useEffect(() => {
    const offs: Promise<() => void>[] = [
      api.on("gateway-status", (s) => setGateway(s)),
      api.on("services-changed", () => refreshServices()),
      api.on("index-progress", (p) => {
        if (p.phase === "done" || p.phase === "cancelled" || p.phase === "error") refreshServices();
      }),
    ];
    // periodic re-check so the VPN banner clears/appears on its own
    const t = window.setInterval(() => {
      if (settings.setupDone) api.gatewayStatus().then(setGateway).catch(() => {});
    }, 30_000);
    return () => {
      offs.forEach((p) => p.then((f) => f()));
      clearInterval(t);
    };
  }, [refreshServices, settings.setupDone]);

  // chat generation events — subscribed ONCE at app level so a running answer keeps updating even
  // after the user leaves the chat page, and is still there (or finished) when they come back.
  const recheckRef = useRef(recheckGateway);
  recheckRef.current = recheckGateway;
  useEffect(() => {
    const patch = (chatId: string, requestId: string, fn: (l: Live) => Live) =>
      setLive((prev) => { const cur = prev[chatId]; return !cur || cur.requestId !== requestId ? prev : { ...prev, [chatId]: fn(cur) }; });
    const offs = [
      api.on("chat-sources", (p) => patch(p.chatId, p.requestId, (s) => ({ ...s, sources: p.sources, searchQuery: p.searchQuery }))),
      api.on("chat-step", (p) => patch(p.chatId, p.requestId, (s) => ({ ...s, steps: [...(s.steps ?? []), p.step] }))),
      api.on("chat-changes", (p) => patch(p.chatId, p.requestId, (s) => ({ ...s, changes: p.changes }))),
      api.on("chat-plan", (p) => patch(p.chatId, p.requestId, (s) => ({ ...s, plan: p.plan }))),
      // permission requests carry their own id (not the chat's requestId); attach to the chat's live turn
      api.on("code-permission-request", (p) =>
        setLive((prev) => { const cur = prev[p.chatId]; return cur && !cur.done ? { ...prev, [p.chatId]: { ...cur, permission: p } } : prev; }),
      ),
      api.on("user-prompt-request", (p) =>
        setLive((prev) => { const cur = prev[p.chatId]; return cur && !cur.done ? { ...prev, [p.chatId]: { ...cur, userPrompt: p } } : prev; }),
      ),
      api.on("chat-delta", (p) => patch(p.chatId, p.requestId, (s) => ({ ...s, content: s.content + p.delta }))),
      api.on("chat-done", (p) => { patch(p.chatId, p.requestId, (s) => ({ ...s, done: p.message, error: null })); setChatsVersion((v) => v + 1); }),
      api.on("chat-error", (p) => {
        patch(p.chatId, p.requestId, (s) => ({ ...s, error: p.error.message }));
        setChatsVersion((v) => v + 1);
        if (p.error.code === "gateway_unreachable") recheckRef.current();
      }),
    ];
    return () => offs.forEach((o) => o.then((f) => f()));
  }, []);

  const updateSettings = useCallback(
    async (patch: Partial<Settings>) => {
      const next = { ...settings, ...patch };
      setSettings(next);
      setSettings(await api.saveSettings(next));
    },
    [settings],
  );

  const toast = useCallback((msg: string) => {
    setToastMsg(msg);
    clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToastMsg(null), 2600);
  }, []);

  // embedding server down → questions use the local model; say so at most every 2 minutes
  const fallbackShown = useRef(0);
  useEffect(() => {
    const off = api.on("embed-fallback", (msg) => {
      if (Date.now() - fallbackShown.current < 120_000) return;
      fallbackShown.current = Date.now();
      toast(msg);
    });
    return () => { off.then((f) => f()); };
  }, [toast]);

  const value = useMemo<Ctx>(
    () => ({
      ready, loadError, settings, updateSettings, services, stats, refreshServices, models, refreshModels,
      gateway, recheckGateway, page, go: setPage, appMode, setAppMode, activeServiceId, setActiveServiceId,
      chatsVersion, bumpChats: () => setChatsVersion((v) => v + 1), live, startLive, failLive, clearLive, answerPermission, answerPrompt, toast, reload,
    }),
    [ready, loadError, settings, updateSettings, services, stats, refreshServices, models, refreshModels, gateway, recheckGateway, page, appMode, setAppMode, activeServiceId, chatsVersion, live, startLive, failLive, clearLive, answerPermission, answerPrompt, toast, reload],
  );

  return (
    <AppCtx.Provider value={value}>
      {children}
      {toastMsg && <div className="toast" role="status">{toastMsg}</div>}
    </AppCtx.Provider>
  );
}

export function useApp(): Ctx {
  const c = useContext(AppCtx);
  if (!c) throw new Error("useApp outside AppProvider");
  return c;
}

function readAppMode(): AppMode {
  try { const m = localStorage.getItem("appMode"); return m === "chat" || m === "code" ? m : "docs"; } catch { return "docs"; }
}

/** mock-mode preview helper: ?page=chat|services|settings|setup */
function initialPage(): Page {
  if (!api.mock) return { name: "newchat" };
  const p = new URLSearchParams(location.search).get("page");
  if (p === "chat") return { name: "chat", chatId: "c1" };
  if (p === "services" || p === "setup") return { name: p };
  if (p === "settings") return { name: "settings" };
  return { name: "newchat" };
}

export function initials(name: string): string {
  const n = name.trim();
  if (!n) return "?";
  const parts = n.split(/[\s._-]+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return n.slice(0, 2).toUpperCase();
}

export function formatBytes(b: number): string {
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(0)} KB`;
  if (b < 1024 ** 3) return `${(b / 1024 / 1024).toFixed(1)} MB`;
  return `${(b / 1024 ** 3).toFixed(2)} GB`;
}

export function timeAgo(ms: number | null): string {
  if (!ms) return "ยังไม่เคย";
  const d = (Date.now() - ms) / 1000;
  if (d < 60) return "เมื่อสักครู่";
  if (d < 3600) return `${Math.floor(d / 60)} นาทีที่แล้ว`;
  if (d < 86400) return `${Math.floor(d / 3600)} ชม. ที่แล้ว`;
  if (d < 172800) return "เมื่อวาน";
  return `${Math.floor(d / 86400)} วันที่แล้ว`;
}

export function visibleModels(models: ModelConfig[]): ModelConfig[] {
  return models.filter((m) => m.enabled && !m.hidden);
}

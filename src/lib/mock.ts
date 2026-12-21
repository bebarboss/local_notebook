// In-memory mock backend used by `npm run dev` in a browser or DOCASK_MOCK=1.
// Never touches the network.

import type { Backend, EventMap, EventName, NewService } from "./api";
import type {
  AgentStep,
  Chat,
  DocItem,
  EmbeddingStatus,
  GatewayInfo,
  GatewayStatus,
  Message,
  ModelConfig,
  PlanStep,
  Service,
  RerankStatus,
  ServiceDatabases,
  ServiceStats,
  Settings,
  Source,
  TestResult,
} from "./types";
import { errorText } from "./gateway";

const MOCK_GATEWAY_URL = "https://gateway.example.com";
const MOCK_IDS = ["godev1", "godev2", "godev3", "gothink1", "gothink2", "gothink3", "text-embedding-3-small"];
/** What the backend builds from the provider's model list: known models keep their switch. */
function loadedModels(baseUrl: string, current: ModelConfig[]): ModelConfig[] {
  const listed = MOCK_IDS.map((id) => current.find((m) => m.id === id) ?? {
    id, name: id, url: `${baseUrl}/v1/chat/completions`, toolCalling: true, vision: false, thinking: true,
    contextWindow: 1_000_000, maxOutputTokens: 64_000, supportsReasoningEffort: ["low", "medium", "high"] as ModelConfig["supportsReasoningEffort"],
    reasoningEffortFormat: "chat-completions", enabled: !id.includes("embed"), hidden: false,
  });
  return [...listed, ...current.filter((m) => m.manual && !MOCK_IDS.includes(m.id))];
}

const now = () => Date.now();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
let seq = 1000;
const uid = (p: string) => `${p}-${(++seq).toString(36)}-${Math.random().toString(36).slice(2, 7)}`;

type Listener = (p: unknown) => void;

export function createMockBackend(): Backend {
  const listeners = new Map<string, Set<Listener>>();
  const emit = <E extends EventName>(e: E, p: EventMap[E]) => listeners.get(e)?.forEach((cb) => cb(p));

  const t0 = now();
  const services: Service[] = [
    { id: "hr", name: "HR · นโยบายบุคคล", code: "HR", color: "#1F4FD1", files: [], excluded: [], folders: ["D:\\Docs\\HR"], model: "godev1", effort: "medium", topK: 5, systemPrompt: "", knowledgeDir: "", createdAt: t0 - 9e8, updatedAt: t0 - 6e5 },
    { id: "pos", name: "POS · ระบบหน้าร้าน", code: "POS", color: "#B45309", files: [], excluded: [], folders: ["D:\\Docs\\POS"], model: "gothink1", effort: "high", topK: 8, systemPrompt: "", knowledgeDir: "", createdAt: t0 - 8e8, updatedAt: t0 - 7.2e6 },
    { id: "pr", name: "จัดซื้อและสัญญา", code: "PR", color: "#0F766E", files: [], excluded: [], folders: ["D:\\Docs\\Procurement"], model: "godev2", effort: "medium", topK: 5, systemPrompt: "", knowledgeDir: "", createdAt: t0 - 7e8, updatedAt: t0 - 3e7 },
    { id: "mt", name: "ประชุมทีม", code: "MT", color: "#7C3AED", files: [], excluded: [], folders: ["D:\\Docs\\Meetings"], model: "godev1", effort: "low", topK: 5, systemPrompt: "", knowledgeDir: "", createdAt: t0 - 6e8, updatedAt: t0 - 8.6e7 },
  ];

  const doc = (id: number, name: string, chunks: number, mb: number, extra: Partial<DocItem> = {}): DocItem => ({
    id,
    path: `D:\\Docs\\${name}`,
    name,
    kind: name.split(".").pop()!.toUpperCase(),
    status: "ready",
    chunkCount: chunks,
    bytes: Math.round(mb * 1024 * 1024),
    progress: 1,
    message: null,
    ...extra,
  });

  const docs: Record<string, DocItem[]> = {
    hr: [
      doc(1, "นโยบายการลา_2569.pdf", 42, 2.4),
      doc(2, "สวัสดิการพนักงาน_2569.pdf", 36, 2.1),
      doc(3, "คู่มือพนักงานใหม่.docx", 18, 1.6, { status: "indexing", progress: 0.64, chunkCount: 0 }),
    ],
    pos: [
      doc(11, "คู่มือ POS v5.pdf", 120, 8.2),
      doc(12, "ขั้นตอนปิดยอดรายวัน.docx", 38, 2.2),
      doc(13, "รหัสข้อผิดพลาด.md", 24, 0.2),
      doc(14, "FAQ หน้าร้าน.txt", 30, 0.1),
    ],
    pr: [
      doc(21, "ระเบียบจัดซื้อ_2568.pdf", 58, 3.1),
      doc(22, "สัญญาแม่แบบ_สแกน.pdf", 0, 1.1, { status: "skipped", message: "ข้าม · PDF สแกน ไม่มีข้อความ" }),
    ],
    mt: [1, 2, 3, 4, 5, 6].map((i) => doc(30 + i, `บันทึกประชุม_ต.ค.${i}.md`, 12, 0.5)),
  };

  const chats: Chat[] = [
    { id: "c1", serviceId: "hr", title: "นโยบายการลาพักร้อน", createdAt: t0 - 3.6e6, updatedAt: t0 - 3e5, mode: "docs" },
    { id: "c2", serviceId: "hr", title: "สิทธิ์ค่ารักษาพยาบาล", createdAt: t0 - 8.6e7, updatedAt: t0 - 8.6e7, mode: "docs" },
    { id: "c3", serviceId: "hr", title: "ขั้นตอนรับพนักงานใหม่", createdAt: t0 - 2e8, updatedAt: t0 - 2e8, mode: "docs" },
    { id: "c4", serviceId: "pos", title: "เครื่องพิมพ์ใบเสร็จไม่ทำงาน", createdAt: t0 - 4e7, updatedAt: t0 - 4e7, mode: "docs" },
    { id: "cg1", serviceId: null, title: "สรุปอีเมลให้หน่อย", createdAt: t0 - 5e6, updatedAt: t0 - 5e5, mode: "chat" },
    { id: "cg2", serviceId: null, title: "ช่วยร่างข้อความลางาน", createdAt: t0 - 9e7, updatedAt: t0 - 9e7, mode: "chat" },
  ];

  const hrSources: Source[] = [
    { n: 1, serviceId: "hr", serviceName: "HR · นโยบายบุคคล", docPath: "D:\\Docs\\HR\\นโยบายการลา_2569.pdf", fileName: "นโยบายการลา_2569.pdf", page: 4, ord: 12, score: 0.86, text: "ข้อ 7 การลาพักผ่อนประจำปี\nพนักงานที่ปฏิบัติงานติดต่อกันครบ 1 ปี มีสิทธิ์ลาพักผ่อนประจำปีได้ 10 วันทำการ การลาต้องยื่นผ่านระบบล่วงหน้าอย่างน้อย 3 วันทำการ และได้รับอนุมัติจากผู้บังคับบัญชาก่อนวันลา" },
    { n: 2, serviceId: "hr", serviceName: "HR · นโยบายบุคคล", docPath: "D:\\Docs\\HR\\นโยบายการลา_2569.pdf", fileName: "นโยบายการลา_2569.pdf", page: 5, ord: 13, score: 0.79, text: "ข้อ 7.2 เมื่อพนักงานมีอายุงานครบ 3 ปี ให้ได้รับสิทธิ์ลาพักผ่อนเพิ่มขึ้นปีละ 1 วันทำการ รวมแล้วไม่เกิน 15 วันทำการต่อปี" },
    { n: 3, knowledge: true, serviceId: "hr", serviceName: "HR · นโยบายบุคคล", docPath: "C:\\Users\\me\\Documents\\DocAsk ความรู้\\HR\\2026-11-02_ใบลาค้างไม่มีผู้อนุมัติ.knowledge.md", fileName: "2026-11-02_ใบลาค้างไม่มีผู้อนุมัติ.knowledge.md", page: null, ord: 0, score: 0.74, text: "# ใบลาค้างไม่มีผู้อนุมัติ\n\n> บันทึกความรู้ · 2026-11-02 · สถานะ: แก้ได้แล้ว\n\n## วิธีแก้ไข\n1. ตรวจว่าหัวหน้าในระบบตรงกับผังองค์กร\n2. ถ้าหัวหน้าลาออก ให้ HR เปลี่ยนผู้อนุมัติก่อน แล้วพนักงานส่งใบลาใหม่" },
  ];

  const messages: Record<string, Message[]> = {
    c1: [
      { id: 1, chatId: "c1", role: "user", content: "พนักงานลาพักร้อนได้กี่วันต่อปี และต้องแจ้งล่วงหน้ากี่วัน", model: null, reasoningEffort: null, sources: [], elapsedMs: null, error: null, createdAt: t0 - 3.6e6 },
      {
        id: 2, chatId: "c1", role: "assistant",
        content: "ตามนโยบายการลา พนักงานที่ทำงานครบ 1 ปีมีสิทธิ์ลาพักร้อน **10 วันทำการต่อปี** [1] และเพิ่มขึ้นปีละ 1 วันเมื่ออายุงานครบ 3 ปี สูงสุด 15 วัน [2]\n\nการลาต้องยื่นผ่านระบบ **ล่วงหน้าอย่างน้อย 3 วันทำการ** และได้รับอนุมัติจากหัวหน้างานก่อนวันลา [1] ถ้าใบลาค้างเพราะไม่มีผู้อนุมัติ เคยแก้โดยให้ HR เปลี่ยนผู้อนุมัติก่อน [3]",
        model: "godev1", reasoningEffort: "medium", sources: hrSources, elapsedMs: 2400, error: null, createdAt: t0 - 3.59e6,
      },
    ],
  };

  let settings: Settings = {
    theme: "system", userName: "navaritrod", setupDone: false, historyTurns: 20, autoDeleteDays: 0,
    topK: 5, threshold: 0.3, chunkSize: 1000, chunkOverlap: 150, embeddingModel: "bge-m3", teamServer: false, lastServiceId: "hr",
    updateUrl: "https://docask.example.internal/latest.json", autoCheckUpdate: true, ocrEnabled: true, keepImages: true, rerank: true, hybrid: true, indexLoad: "normal", font: "looped", textSize: "m", startHidden: true, knowledgeDupCheck: true, knowledgeDupThreshold: 0.85, codeCommands: [], externalMcp: false, externalMcpWrite: false,
  };
  try {
    const saved = localStorage.getItem("docask-mock-settings");
    if (saved) settings = { ...settings, ...JSON.parse(saved) };
  } catch { /* storage unavailable */ }
  // preview helper: ?setup=done skips the wizard
  if (new URLSearchParams(location.search).get("setup") === "done") settings.setupDone = true;

  let gateway: GatewayInfo = {
    provider: "gosoft",
    groupName: "Gosoft Agent Gateway", displayName: "Gosoft Agent Gateway",
    url: MOCK_GATEWAY_URL, apiType: "Chat Completions",
    hasKey: true, keyLast4: "x7Kp", lastTestAt: t0 - 3e6, lastTestPassed: 5, lastTestTotal: 6,
    usageSupported: true,
  };
  const providers = [
    { id: "gosoft" as const, name: "Gosoft Agent Gateway", summary: "ใส่ Gateway URL และ Virtual Key ที่ได้จาก Admin · ใช้ผ่าน VPN บริษัท", defaultUrl: "", urlLocked: false },
    { id: "openai" as const, name: "OpenAI", summary: "ใช้ OpenAI API key (ไม่มี ChatGPT plan sign-in)", defaultUrl: "https://api.openai.com", urlLocked: true },
    { id: "anthropic" as const, name: "Anthropic", summary: "เข้าสู่ระบบด้วย Claude plan หรือใส่ Anthropic API key", defaultUrl: "https://api.anthropic.com", urlLocked: true },
    { id: "google" as const, name: "Google Gemini", summary: "ใช้ Google AI Studio key สำหรับ Gemini API", defaultUrl: "https://generativelanguage.googleapis.com/v1beta/openai", urlLocked: true },
    { id: "xai" as const, name: "xAI", summary: "ใช้ xAI API key สำหรับ Grok", defaultUrl: "https://api.x.ai", urlLocked: true },
    { id: "cloudflare" as const, name: "Cloudflare", summary: "ใส่ URL ของ AI Gateway (compat) + API token", defaultUrl: "https://gateway.ai.cloudflare.com/v1/ACCOUNT_ID/GATEWAY_ID/compat", urlLocked: false },
    { id: "trustedrouter" as const, name: "TrustedRouter", summary: "ใช้ TrustedRouter API key สำหรับโมเดลจากหลาย provider", defaultUrl: "https://api.trustedrouter.com", urlLocked: true },
    { id: "privatemode" as const, name: "Privatemode", summary: "ใช้ Privatemode API key สำหรับโมเดลบน confidential computing", defaultUrl: "https://proxyless-api.privatemode.ai", urlLocked: true },
    { id: "openai-compatible" as const, name: "Any OpenAI-compatible endpoint", summary: "Azure, Bedrock, Mistral, DeepSeek, Ollama, vLLM หรือ endpoint ของคุณ", defaultUrl: "https://", urlLocked: false },
  ];
  let models: ModelConfig[] = loadedModels(gateway.url, []).map((m) => (m.id === "gothink3" ? { ...m, hidden: true } : m));
  let status: GatewayStatus = { state: "ok", message: null, checkedAt: now() };
  let localBgeM3 = false;
  let pendingLink: { url: string; token: string } | null = null;
  let embedServer = { url: "", hasToken: false, tokenLast4: null as string | null, builtin: false, tokenLocked: false, owner: false };
  let embedding: EmbeddingStatus = { model: "bge-m3", ready: true, path: "%APPDATA%\\DocAsk\\models\\bge-m3", sizeBytes: 568e6 };
  const databases: Record<string, ServiceDatabases> = {};
  const streams = new Map<string, { stopped: boolean }>();
  let updateAvailable = false;
  let reranker: RerankStatus & { model: "mmarco-mMiniLMv2-L12" } = { model: "mmarco-mMiniLMv2-L12", ready: false, path: "%APPDATA%\\DocAsk\\models\\mmarco-mMiniLMv2-L12", sizeBytes: null };

  // simulate the indexing file in HR advancing
  const indexTimer = setInterval(() => {
    const d = docs.hr.find((x) => x.status === "indexing");
    if (!d) return clearInterval(indexTimer);
    d.progress = Math.min(1, d.progress + 0.04);
    emit("index-progress", { serviceId: "hr", jobId: "mock", docPath: d.path, fileName: d.name, done: 2, total: 3, docProgress: d.progress, phase: "embedding", message: null });
    if (d.progress >= 1) {
      d.status = "ready";
      d.chunkCount = 18;
      emit("index-progress", { serviceId: "hr", jobId: "mock", docPath: null, fileName: null, done: 3, total: 3, docProgress: 1, phase: "done", message: null });
    }
  }, 1200);

  const stats = (s: Service): ServiceStats => {
    const list = docs[s.id] ?? [];
    return {
      serviceId: s.id,
      documents: list.length,
      chunks: list.reduce((a, d) => a + d.chunkCount, 0),
      bytes: list.reduce((a, d) => a + d.bytes, 0),
      indexBytes: list.reduce((a, d) => a + d.chunkCount, 0) * 6500,
      skipped: list.filter((d) => d.status === "skipped").length,
      indexing: list.filter((d) => d.status === "indexing" || d.status === "queued").length,
      lastIndexedAt: s.updatedAt,
    };
  };

  const answerFor = (q: string, svc: Service): { text: string; sources: Source[] } => {
    if (/sql|คิวรี่|ตาราง/i.test(q) && svc.id === "hr") {
      return {
        text: "ดูผู้อนุมัติการลาได้จากตาราง **PS_GP_ABS_SS_STA** [1]\n\n```sql\nSELECT * FROM SYSADM.PS_GP_ABS_SS_STA WHERE EMPLID = '{EMPLID}';\n```\n[1]\n\nแทน `{EMPLID}` ด้วยรหัสพนักงาน 7 หลัก",
        sources: hrSources,
      };
    }
    if (svc.id === "hr") return { text: messages.c1[1].content, sources: hrSources };
    const list = (docs[svc.id] ?? []).filter((d) => d.status === "ready");
    const sources: Source[] = list.slice(0, 2).map((d, i) => ({
      n: i + 1, serviceId: svc.id, serviceName: svc.name, docPath: d.path, fileName: d.name, page: d.kind === "PDF" ? 3 + i : null, ord: i, score: 0.8 - i * 0.07,
      text: `(ข้อความตัวอย่างจาก ${d.name}) เนื้อหาที่เกี่ยวข้องกับคำถาม "${q.slice(0, 30)}" อยู่ในส่วนนี้ของเอกสาร`,
    }));
    if (!sources.length) return { text: "ไม่พบข้อมูลที่เกี่ยวข้องในเอกสารของ service นี้", sources: [] };
    return {
      text: `จากเอกสารใน ${svc.name} คำตอบโดยสรุปคือ **นี่เป็นคำตอบสมมติใน mock mode** [1] ซึ่งอ้างอิงจากเอกสารตัวอย่าง และมีรายละเอียดเพิ่มเติมในเอกสารอีกฉบับ [2]`,
      sources,
    };
  };

  const persist = () => {
    try { localStorage.setItem("docask-mock-settings", JSON.stringify(settings)); } catch { /* ignore */ }
  };

  let autostart = false;
  const notes: Record<string, number> = {};
  const backend: Backend = {
    mock: true,
    appInfo: async () => ({ version: "0.1.0", dataDir: "%APPDATA%\\DocAsk", mock: true }),
    getSettings: async () => (await wait(150), clone(settings)),
    getAutostart: async () => autostart,
    setAutostart: async (on) => (autostart = on),
    saveSettings: async (s) => { settings = clone(s); persist(); return clone(settings); },
    listProviders: async () => clone(providers),
    getGateway: async () => clone(gateway),
    setProvider: async (provider, url) => {
      const p = providers.find((x) => x.id === provider) ?? providers[0];
      const changed = p.id !== gateway.provider || (url?.trim() || p.defaultUrl).replace(/\/+$/, "") !== gateway.url;
      const nextUrl = (url?.trim() || p.defaultUrl).replace(/\/+$/, "");
      gateway = {
        ...gateway,
        provider: p.id,
        groupName: p.name,
        displayName: p.name,
        url: nextUrl,
        usageSupported: p.id === "gosoft",
        lastTestAt: null,
        lastTestPassed: null,
        lastTestTotal: null,
      };
      if (changed) models = [];
      return clone(gateway);
    },
    setGatewayUrl: async (url) => { gateway = { ...gateway, url: url.trim().replace(/\/+$/, "") }; return clone(gateway); },
    saveApiKey: async (key) => {
      await wait(300);
      gateway = { ...gateway, hasKey: true, keyLast4: key.trim().slice(-4) };
      return clone(gateway);
    },
    beginClaudeSignIn: async () => {
      await wait(100);
      return "https://claude.com/cai/oauth/authorize?mock=1";
    },
    finishClaudeSignIn: async () => {
      await wait(400);
      gateway = { ...gateway, hasKey: true, keyLast4: "plan", provider: "anthropic", displayName: "Anthropic", groupName: "Anthropic" };
      return clone(gateway);
    },
    signInClaudePlan: async () => {
      await wait(400);
      gateway = { ...gateway, hasKey: true, keyLast4: "plan", provider: "anthropic", displayName: "Anthropic", groupName: "Anthropic" };
      return clone(gateway);
    },
    cancelClaudeSignIn: async () => {},
    removeProvider: async () => {
      gateway = {
        ...gateway,
        provider: "gosoft",
        groupName: "Gosoft Agent Gateway",
        displayName: "Gosoft Agent Gateway",
        hasKey: false,
        keyLast4: null,
        url: "",
        usageSupported: true,
        lastTestAt: null,
        lastTestPassed: null,
        lastTestTotal: null,
      };
      models = [];
      settings = { ...settings, setupDone: false };
      persist();
    },
    gatewayStatus: async () => clone(status),
    checkGateway: async () => {
      await wait(500);
      status = gateway.hasKey ? { state: "ok", message: null, checkedAt: now() } : { state: "error", message: errorText(401, ""), checkedAt: now() };
      emit("gateway-status", status);
      return clone(status);
    },
    gatewayKeyUsage: async () => {
      await wait(400);
      if (!gateway.hasKey) return null;
      return {
        keyAlias: "docask-demo", spend: 3.4217, maxBudget: 20, softBudget: null,
        budgetDuration: "30d", budgetResetAt: new Date(now() + 9 * 86400000).toISOString(),
        expires: null, tpmLimit: 200000, rpmLimit: 120, maxParallelRequests: null,
        models: ["gpt-4o", "claude-sonnet", "gemini-1.5-pro"],
      };
    },
    gatewayKeyActivity: async (startDate, endDate) => {
      await wait(400);
      if (!gateway.hasKey) return null;
      const d0 = new Date(startDate), d1 = new Date(endDate);
      const days = Math.max(1, Math.round((d1.getTime() - d0.getTime()) / 86400000) + 1);
      const daily = Array.from({ length: Math.min(days, 30) }, (_, i) => {
        const dt = new Date(d0.getTime() + i * 86400000);
        const spend = 0.5 + Math.random() * 4;
        return { date: dt.toISOString().slice(0, 10), spend, totalTokens: Math.round(spend * 700000), requests: Math.round(spend * 25) };
      });
      const sum = (f: (x: typeof daily[number]) => number) => daily.reduce((a, x) => a + f(x), 0);
      const totalTokens = sum((x) => x.totalTokens), requests = sum((x) => x.requests), spend = sum((x) => x.spend);
      return {
        total: { spend, promptTokens: Math.round(totalTokens * 0.96), completionTokens: Math.round(totalTokens * 0.04), totalTokens, requests, successfulRequests: requests, failedRequests: 0 },
        daily,
        models: [
          { model: "gw/godev1", spend: spend * 0.556, totalTokens: Math.round(totalTokens * 0.2), requests: Math.round(requests * 0.6) },
          { model: "gw/gothink1", spend: spend * 0.311, totalTokens: Math.round(totalTokens * 0.6), requests: Math.round(requests * 0.26) },
          { model: "gw/godev2", spend: spend * 0.132, totalTokens: Math.round(totalTokens * 0.19), requests: Math.round(requests * 0.13) },
          { model: "gw/gothink2", spend: spend * 0.001, totalTokens: Math.round(totalTokens * 0.01), requests: Math.round(requests * 0.01) },
        ],
      };
    },
    listModels: async () => clone(models),
    saveModels: async (m) => { models = clone(m); return clone(models); },
    refreshProviderModels: async () => { models = loadedModels(gateway.url, models); return clone(models); },
    importVsCodeModels: async () => { await wait(300); models = loadedModels(gateway.url, models); return clone(models); },
    testModels: async (only) => {
      const results: TestResult[] = [];
      for (const m of models.filter((x) => x.enabled && (!only || only.includes(x.id)))) {
        const elapsed = 900 + Math.round(Math.random() * 3000);
        await wait(350);
        const r: TestResult = m.id === "gothink3"
          ? { model: m.id, ok: false, reply: null, error: errorText(403, ""), status: 403, elapsedMs: 420 }
          : { model: m.id, ok: true, reply: "GOSOFT LITELLM OK", error: null, status: 200, elapsedMs: elapsed };
        results.push(r);
        emit("gateway-test-result", r);
      }
      models = models.map((m) => {
        const r = results.find((x) => x.model === m.id);
        return r ? { ...m, hidden: !r.ok } : m;
      });
      gateway = { ...gateway, lastTestAt: now(), lastTestPassed: results.filter((r) => r.ok).length, lastTestTotal: results.length };
      return results;
    },
    listServices: async () => (await wait(200), clone(services)),
    serviceStats: async () => services.map(stats),
    createService: async (n: NewService) => {
      const s: Service = { ...n, files: [], excluded: [], knowledgeDir: "", id: uid("svc"), createdAt: now(), updatedAt: now() };
      services.push(s);
      docs[s.id] = [];
      emit("services-changed", null);
      return clone(s);
    },
    serviceDatabases: async (sid) => clone(databases[sid] ?? { enabled: false, items: [] }),
    saveServiceDatabases: async (sid, data) => {
      if (data.items.some((d) => !d.name.trim())) throw { code: "invalid", message: "ใส่ชื่อฐานข้อมูลให้ครบ" };
      databases[sid] = { enabled: data.enabled, items: data.items.map((d) => ({ ...d, id: d.id || crypto.randomUUID() })) };
      return clone(databases[sid]);
    },
    prepareQuery: async (_sid, _db, sql) => {
      if (sql.includes("{")) throw { code: "sql_blocked", message: "ยังมีค่าที่ต้องแทน เช่น {EMPLID} — แก้เป็นค่าจริงก่อน" };
      if (!/^\s*(select|with)\b/i.test(sql)) throw { code: "sql_blocked", message: "รันได้เฉพาะ SELECT — คำสั่งอื่นอาจแก้ข้อมูล" };
      return `SELECT * FROM (\n${sql.trim()}\n) WHERE ROWNUM <= 1000`;
    },
    parseQueryResult: async (_sid, _db, text) => {
      if (/^ORA-/.test(text)) return { columns: [], rows: [], truncated: false, error: text };
      const [head, ...rows] = text.trim().split(/\r?\n/).map((l) => l.split(l.includes("\t") ? "\t" : ","));
      return { columns: head, rows, truncated: false, error: null };
    },
    updateService: async (s) => {
      const i = services.findIndex((x) => x.id === s.id);
      if (i >= 0) services[i] = { ...s, updatedAt: now() };
      emit("services-changed", null);
      return clone(services[i]);
    },
    deleteService: async (id, deleteChats) => {
      const i = services.findIndex((x) => x.id === id);
      if (i >= 0) services.splice(i, 1);
      delete docs[id];
      if (deleteChats) for (let j = chats.length - 1; j >= 0; j--) if (chats[j].serviceId === id) chats.splice(j, 1);
      emit("services-changed", null);
    },
    listDocuments: async (sid) => (await wait(150), clone(docs[sid] ?? [])),
    addDocuments: async (sid, paths) => {
      const list = (docs[sid] ??= []);
      for (const p of paths) {
        const name = p.split(/[\\/]/).pop() || p;
        list.push(doc(++seq, name, 20, 0.8, { path: p, status: "queued", chunkCount: 0, progress: 0 }));
      }
      emit("services-changed", null);
    },
    removeDocument: async (sid, id) => {
      const d = (docs[sid] ?? []).find((x) => x.id === id);
      const svc = services.find((x) => x.id === sid);
      if (d && svc) {
        if (svc.files.includes(d.path)) svc.files = svc.files.filter((f) => f !== d.path);
        else svc.excluded = [...svc.excluded, d.path];
      }
      docs[sid] = (docs[sid] ?? []).filter((x) => x.id !== id);
      emit("services-changed", null);
    },
    restoreDocument: async (sid, path) => {
      const svc = services.find((x) => x.id === sid)!;
      svc.excluded = svc.excluded.filter((f) => f !== path);
      const name = path.split(/[\\/]/).pop() || path;
      (docs[sid] ??= []).push(doc(++seq, name, 20, 0.8, { path, status: "queued", chunkCount: 0, progress: 0 }));
      emit("services-changed", null);
      return clone(svc);
    },
    // pictures: the first cited document of each answer "has" a screenshot and a diagram
    sourceImages: async (src) => (await wait(120), src.n === 1 ? [{ id: 1, w: 640, h: 400 }, { id: 2, w: 480, h: 480 }] : []),
    imageData: async (_sid, id) => mockPicture(id),
    reindexService: async (sid) => { emit("index-progress", { serviceId: sid, jobId: "mock", docPath: null, fileName: null, done: 0, total: 0, docProgress: 1, phase: "done", message: null }); },
    cancelIndex: async () => {},
    exportServiceZip: async (sid, dest) => {
      const s = services.find((x) => x.id === sid)!;
      for (let d = 1; d <= 6; d++) { await wait(150); emit("share-progress", { phase: "export", done: d, total: 6 }); }
      return { path: `${dest}\\DocAsk-${s.code}-${s.name}.zip`, documents: 6, bytes: 12_400_000, missing: 0 };
    },
    importServiceZip: async (zip, dest, reembed) => {
      if (!reembed && zip.includes("e5")) throw { code: "embedding_mismatch", message: "ไฟล์นี้ทำ index ด้วยโมเดล multilingual-e5-small แต่เครื่องนี้ใช้ bge-m3 — เปลี่ยนโมเดลให้ตรงกันก่อน หรือนำเข้าแล้วทำ index ใหม่ในเครื่องนี้" };
      for (let d = 1; d <= 4; d++) { await wait(150); emit("share-progress", { phase: "import", done: d, total: 4 }); }
      const s: Service = { ...services[0], id: `imp${services.length}`, name: "นโยบาย (นำเข้า)", code: "IMP", folders: [`${dest}\\นโยบาย\\docs`], files: [], excluded: [] };
      services.push(s);
      emit("services-changed", null);
      return clone(s);
    },
    moveServiceFolder: async (sid, from, to) => {
      const i = services.findIndex((s) => s.id === sid);
      services[i] = { ...services[i], folders: services[i].folders.map((f) => (f === from ? to : f)) };
      return clone(services.find((s) => s.id === sid)!);
    },
    listChats: async (sid, query, mode) => {
      const q = query.trim().toLowerCase();
      const floating = mode ?? "chat";
      return clone(
        chats
          .filter((c) => (sid === null ? c.mode === floating : c.serviceId === sid) && (!q || c.title.toLowerCase().includes(q)))
          .sort((a, b) => b.updatedAt - a.updatedAt),
      );
    },
    getChat: async (cid) => {
      const c = chats.find((x) => x.id === cid);
      if (!c) throw { code: "not_found", message: "ไม่พบแชตนี้" };
      return clone(c);
    },
    getMessages: async (cid) => (await wait(120), clone(messages[cid] ?? [])),
    renameChat: async (cid, title) => {
      const c = chats.find((x) => x.id === cid)!;
      c.title = title;
      return clone(c);
    },
    deleteChat: async (cid) => {
      const i = chats.findIndex((x) => x.id === cid);
      if (i >= 0) chats.splice(i, 1);
      delete messages[cid];
    },
    deleteAllChats: async () => { chats.splice(0); for (const k of Object.keys(messages)) delete messages[k]; },
    ask: async (req) => {
      if (status.state !== "ok") throw { code: "gateway_unreachable", message: errorText(0, "") };
      const existing = req.chatId ? chats.find((c) => c.id === req.chatId) : null;
      const chatMode = existing ? existing.mode : (req.mode ?? "docs");
      const isChat = chatMode === "chat";
      const isCode = chatMode === "code";
      const floating = isChat || isCode;
      const svc = floating ? null : services.find((s) => s.id === req.serviceId)!;
      const projectDir = isCode ? (req.projectDir ?? existing?.projectDir ?? "D:\\proj") : null;
      // only an attachment, no text: the backend uses its OCR as the query and shows a short label
      const fromAttachment = !req.question.trim() && !!(req.attachments && req.attachments.length);
      const shownContent = fromAttachment ? "ค้นหาจากรูป/ไฟล์ที่แนบ" : req.question;
      let chatId = req.chatId;
      if (!chatId) {
        chatId = uid("chat");
        chats.push({ id: chatId, serviceId: svc?.id ?? null, title: shownContent.trim().slice(0, 40), createdAt: now(), updatedAt: now(), mode: chatMode, projectDir });
        messages[chatId] = [];
      }
      const userMessage: Message = { id: ++seq, chatId, role: "user", content: shownContent, model: null, reasoningEffort: null, sources: [], elapsedMs: null, error: null, createdAt: now() };
      messages[chatId].push(userMessage);
      const requestId = req.requestId ?? uid("req");
      const st = { stopped: false };
      streams.set(requestId, st);
      const cid = chatId;
      (async () => {
        const started = now();
        // floating chat (general or code): no documents, no sources
        if (floating) {
          const atts = req.attachments ?? [];
          const attLine = atts.length
            ? `\n\n📎 แนบ ${atts.length} ไฟล์: ${atts.map((p: string) => p.split(/[/\\]/).pop()).join(", ")} (ของจริงจะอ่านข้อความ/OCR มาเป็น context)`
            : "";
          // coding mode (mock): emit code steps + a changeset, then a summary answer with undo
          if (isCode) {
            const plan: PlanStep[] = [
              { text: "อ่านโครงสร้างโปรเจค", status: "running" },
              { text: "แก้ main.py", status: "pending" },
              { text: "รันตรวจงาน", status: "pending" },
            ];
            emit("chat-plan", { requestId, chatId: cid, plan: clone(plan) });
            emit("chat-step", { requestId, chatId: cid, step: { kind: "codelist", detail: ".", found: 0 } });
            await wait(250);
            emit("chat-step", { requestId, chatId: cid, step: { kind: "coderead", detail: "main.py", found: 0 } });
            await wait(250);
            plan[0].status = "done"; plan[1].status = "running";
            emit("chat-plan", { requestId, chatId: cid, plan: clone(plan) });
            emit("chat-step", { requestId, chatId: cid, step: { kind: "codeedit", detail: "main.py", found: 0 } });
            await wait(250);
            plan[1].status = "done"; plan[2].status = "running";
            emit("chat-plan", { requestId, chatId: cid, plan: clone(plan) });
            emit("chat-step", { requestId, chatId: cid, step: { kind: "coderun", detail: "python main.py", found: 1 } });
            await wait(200);
            plan[2].status = "done";
            emit("chat-plan", { requestId, chatId: cid, plan: clone(plan) });
            emit("chat-step", { requestId, chatId: cid, step: { kind: "done", detail: "", found: 0 } });
            const items = [
              { path: "main.py", kind: "modify" as const, before: "print('hi')\n", after: "print('world')\n" },
              { path: "notes/new.txt", kind: "create" as const, before: null, after: "ไฟล์ตัวอย่าง (mock)\n" },
            ];
            emit("chat-changes", { requestId, chatId: cid, root: projectDir ?? "", changes: clone(items) });
            const codeText = "แก้ให้แล้ว (mock): เปลี่ยน **main.py** ให้พิมพ์ world และสร้าง **notes/new.txt** · รัน `python main.py` ผ่าน — ตรวจ diff ด้านบน ถ้าไม่โอเคกดย้อนกลับได้";
            await wait(200);
            let cout = "";
            const cparts = codeText.match(/.{1,6}/gsu) ?? [];
            for (const p of cparts) { if (st.stopped) break; await wait(25); cout += p; emit("chat-delta", { requestId, chatId: cid, delta: p }); }
            const cmsg: Message = { id: ++seq, chatId: cid, role: "assistant", content: cout, model: req.model, reasoningEffort: req.effort, sources: [], elapsedMs: now() - started, error: st.stopped ? "หยุดโดยผู้ใช้" : null, createdAt: now(), changes: { root: projectDir ?? "", items: clone(items) }, plan: clone(plan) };
            messages[cid].push(cmsg);
            const cc = chats.find((x) => x.id === cid);
            if (cc) cc.updatedAt = now();
            streams.delete(requestId);
            emit("chat-done", { requestId, chatId: cid, message: clone(cmsg) });
            return;
          }
          // web research (mock): emit a couple of steps + fake web sources
          let webSources: Source[] = [];
          if (req.web) {
            emit("chat-step", { requestId, chatId: cid, step: { kind: "websearch", detail: req.question.slice(0, 24), found: 2 } });
            await wait(250);
            emit("chat-step", { requestId, chatId: cid, step: { kind: "webread", detail: "example.com", found: 0 } });
            await wait(200);
            emit("chat-step", { requestId, chatId: cid, step: { kind: "done", detail: "", found: 0 } });
            webSources = [
              { n: 1, web: true, serviceId: "", serviceName: "เว็บ", docPath: "https://example.com/a", fileName: "ตัวอย่างผลเว็บ A", page: null, ord: 0, score: 0, text: "เนื้อหาสมมติจากเว็บ A" },
              { n: 2, web: true, serviceId: "", serviceName: "เว็บ", docPath: "https://example.org/b", fileName: "ตัวอย่างผลเว็บ B", page: null, ord: 0, score: 0, text: "เนื้อหาสมมติจากเว็บ B" },
            ];
            emit("chat-sources", { requestId, chatId: cid, sources: clone(webSources) });
          }
          const webLine = req.web ? "นี่เป็นคำตอบสมมติจาก **ค้นเว็บ** (mock) อ้างอิง [1][2]" : `นี่เป็นคำตอบสมมติในโหมด **คุยทั่วไป** (mock) — ตอบจากความรู้ทั่วไป ไม่ได้ค้นเอกสาร\n\nถ้าต้องการอ้างอิงข้อมูลบริษัท ให้สลับไปโหมด "คุยจากเอกสาร"`;
          const text = `${webLine}${attLine}`;
          await wait(300);
          let out = "";
          const parts = text.match(/.{1,6}/gsu) ?? [];
          for (const p of parts) { if (st.stopped) break; await wait(30); out += p; emit("chat-delta", { requestId, chatId: cid, delta: p }); }
          const msg: Message = { id: ++seq, chatId: cid, role: "assistant", content: out, model: req.model, reasoningEffort: req.effort, sources: webSources, elapsedMs: now() - started, error: st.stopped ? "หยุดโดยผู้ใช้" : null, createdAt: now() };
          messages[cid].push(msg);
          const c = chats.find((x) => x.id === cid);
          if (c) c.updatedAt = now();
          streams.delete(requestId);
          emit("chat-done", { requestId, chatId: cid, message: clone(msg) });
          return;
        }
        const { text, sources } = answerFor(req.question, svc!);
        const base = req.allServices ? sources.map((s) => ({ ...s })) : sources;
        const ranked = settings.rerank && reranker.ready ? base.map((s, i) => ({ ...s, rerankScore: 0.97 - i * 0.21 })) : base;
        const srcs = settings.hybrid ? ranked.map((s, i) => (i === 0 ? { ...s, keyword: true } : s)) : ranked;
        // like the app: a short question after an answer is searched together with the last question
        const prevQ = messages[cid].filter((m) => m.role === "user").slice(-2, -1)[0]?.content;
        const searchQuery = prevQ && req.question.trim().length < 60 ? `${prevQ} ${req.question.trim()}` : undefined;
        await wait(400);
        const steps: AgentStep[] = [];
        emit("chat-sources", { requestId, chatId: cid, sources: srcs, searchQuery });
        let out = "";
        const parts = text.match(/.{1,6}/gsu) ?? [];
        for (const p of parts) {
          if (st.stopped) break;
          await wait(35);
          out += p;
          emit("chat-delta", { requestId, chatId: cid, delta: p });
        }
        const msg: Message = { id: ++seq, chatId: cid, role: "assistant", content: out, model: req.model, reasoningEffort: req.effort, sources: srcs, elapsedMs: now() - started, error: st.stopped ? "หยุดโดยผู้ใช้" : null, createdAt: now(), searchQuery, steps: steps.length ? steps : undefined };
        messages[cid].push(msg);
        const c = chats.find((x) => x.id === cid);
        if (c) c.updatedAt = now();
        streams.delete(requestId);
        status = { state: "ok", message: null, checkedAt: now() };
        emit("gateway-status", status);
        emit("chat-done", { requestId, chatId: cid, message: msg });
      })();
      return { requestId, chatId, userMessage };
    },
    stop: async (rid) => { const s = streams.get(rid); if (s) s.stopped = true; },
    openSource: async () => {},
    downloadServiceFiles: async () => { await wait(900); return 7; },
    knowledgeInfo: async (sid) => ({ dir: services.find((x) => x.id === sid)?.knowledgeDir || "C:\\Users\\me\\Documents\\DocAsk ความรู้\\" + (services.find((x) => x.id === sid)?.name ?? ""), notes: notes[sid] ?? 0 }),
    cancelKnowledgeDraft: async () => {},
    readNote: async (_s, path) => {
      await wait(300);
      return path.includes("ใหม่")
        ? "# OT ไม่ขึ้นใน Payable Time\n\n> บันทึกความรู้ · 2026-11-18 · สถานะ: ยังไม่ยืนยัน\n\n## ปัญหา / อาการ\nOT ไม่ขึ้น\n\n## วิธีแก้ไข\n1. รัน Time Administration ใหม่"
        : "# OT หายจากรายงาน\n\n> บันทึกความรู้ · 2026-11-10 · สถานะ: แก้ได้แล้ว\n\n## ปัญหา / อาการ\nยอด OT หาย\n\n## วิธีแก้ไข\n1. ตรวจ TRC ของพนักงาน";
    },
    mergeNotes: async () => {
      await wait(1500);
      return { title: "OT ไม่ขึ้นใน Payable Time", markdown: "## ปัญหา / อาการ\nOT ไม่ขึ้น / ยอดหายจากรายงาน\n\n## สาเหตุ\nไม่ระบุ\n\n## การตรวจสอบ\n1. ดูเวลาที่ลงไว้\n\n## วิธีแก้ไข\n1. ตรวจ TRC ของพนักงาน **(ได้ผล)**\n2. รัน Time Administration ใหม่ **(ยังไม่ยืนยัน)**\n\n## เอกสารอ้างอิง\nไม่ระบุ" };
    },
    saveMergedNote: async () => { await wait(400); return "C:\\mock\\merged.knowledge.md"; },
    keepNotesApart: async () => {},
    draftKnowledge: async () => {
      await wait(1200);
      return [
        { title: "OT ไม่ขึ้นใน Payable Time", markdown: "## ปัญหา / อาการ\nพนักงานลง OT แล้วแต่ยอดไม่ขึ้นในรายงาน\n\n## สาเหตุ\nยังไม่ได้รัน Time Administration\n\n## การตรวจสอบ\n1. ดูเวลาที่ลงไว้\n\n```sql\nSELECT * FROM SYSADM.PS_TL_RPTD_TIME WHERE EMPLID = '{EMPLID}';\n```\n\n## วิธีแก้ไข\n1. รัน Time Administration ของช่วงวันนั้น\n\n## เอกสารอ้างอิง\n- SQL_Query_Manual.pdf หน้า 21" },
        { title: "ลาไม่ขึ้นให้หัวหน้าอนุมัติ", markdown: "## ปัญหา / อาการ\nใบลาค้าง ไม่มีผู้อนุมัติ\n\n## สาเหตุ\nไม่ระบุ\n\n## การตรวจสอบ\n1. ดูผู้อนุมัติของพนักงาน\n\n## วิธีแก้ไข\nไม่ระบุ\n\n## เอกสารอ้างอิง\n- SQL_Query_Manual.pdf หน้า 30" },
      ];
    },
    saveKnowledge: async (sid, _cid, date, list) => {
      await wait(300);
      notes[sid] = (notes[sid] ?? 0) + list.length;
      const saved = list.map((n) => `C:\\Users\\me\\Documents\\DocAsk ความรู้\\${date}_${n.title}-ใหม่.knowledge.md`);
      // the background duplicate check, as the app reports it
      setTimeout(() => emit("knowledge-duplicate", {
        serviceId: sid, path: saved[0], title: list[0].title,
        similar: [{ path: "C:\\Users\\me\\Documents\\DocAsk ความรู้\\2026-11-10_OT-หายจากรายงาน.knowledge.md", title: "OT หายจากรายงาน", similarity: 0.91 }],
      }), 1200);
      return saved;
    },
    openKnowledgeFolder: async () => {},
    embeddingStatus: async () => clone(embedding),
    downloadEmbedding: async (model) => {
      embedding = { ...embedding, model, ready: false };
      const total = 118_000_000;
      for (let d = 0; d <= total; d += total / 20) {
        await wait(120);
        emit("embed-download", { model, file: "onnx/model_quantized.onnx", downloaded: d, total, done: false, error: null });
      }
      if (model === "bge-m3") localBgeM3 = true;
      if (!settings.embeddingModel.startsWith("server:")) embedding = { model, ready: true, path: `%APPDATA%\\DocAsk\\models\\${model}`, sizeBytes: total };
      emit("embed-download", { model, file: "", downloaded: total, total, done: true, error: null });
    },
    useEmbeddingFolder: async (model, folder) => { embedding = { model, ready: true, path: folder, sizeBytes: null }; return clone(embedding); },
    // like this company's Gateway today: no embedding model for the key
    gatewayEmbeddingModels: async () => { await wait(400); return []; },
    testGatewayEmbedding: async (model) => {
      await wait(500);
      if (!model.trim()) throw { code: "invalid", message: "ใส่ชื่อโมเดลก่อน" };
      return { dims: model.includes("3-small") ? 1536 : 1024, ms: 420, similar: 0.82, unrelated: 0.31 };
    },
    useGatewayEmbedding: async (model) => {
      await wait(500);
      settings = { ...settings, embeddingModel: `gateway:${model}` };
      embedding = { model: `gateway:${model}`, ready: true, path: null, sizeBytes: null };
      return clone(embedding);
    },
    embedServerInfo: async () => clone(embedServer),
    setEmbedServer: async (url, token) => {
      await wait(200);
      const u = url.trim().replace(/\/+$/, "").replace(/\/v1$/, "");
      if (!/^https:\/\/\S+$/.test(u) && !/^http:\/\/(localhost|127\.|100\.|[^/]*\.ts\.net)/.test(u)) {
        throw { code: "invalid_url", message: "http:// ใช้ได้เฉพาะ localhost หรือที่อยู่ Tailscale (100.x.x.x, *.ts.net) — ที่อื่นต้องเป็น https://" };
      }
      if (token && token.trim().length < 16) throw { code: "key_format", message: "Token ต้องยาวอย่างน้อย 16 ตัวและไม่มีช่องว่าง" };
      embedServer = { ...embedServer, url: u, owner: embedServer.owner || !!token, hasToken: embedServer.hasToken || !!token, tokenLast4: token ? token.trim().slice(-4) : embedServer.tokenLast4 };
      return clone(embedServer);
    },
    testEmbedServer: async () => {
      await wait(700);
      if (!embedServer.hasToken) throw { code: "no_key", message: "ยังไม่ได้ใส่ token ของเซิร์ฟเวอร์ embedding" };
      const ready = embedding.model === "bge-m3" || localBgeM3;
      return { model: "bge-m3", device: "cpu", dims: 1024, ms: 380, similar: 0.86, unrelated: 0.34, fallbackModel: "bge-m3", fallbackReady: ready, fallbackMatch: ready ? 0.993 : null };
    },
    useEmbedServer: async (model) => {
      await wait(500);
      settings = { ...settings, embeddingModel: `server:${model}` };
      embedding = { model: `server:${model}`, ready: true, path: embedServer.url, sizeBytes: null };
      return clone(embedding);
    },
    forgetEmbedServer: async () => {
      if (settings.embeddingModel.startsWith("server:")) throw { code: "in_use", message: "กำลังใช้เซิร์ฟเวอร์นี้ทำ embedding — เปลี่ยนไปใช้โมเดลในเครื่องก่อน" };
      embedServer = { url: "", hasToken: false, tokenLast4: null, builtin: false, tokenLocked: false, owner: false };
      return clone(embedServer);
    },
    teamStatus: async () => ({
      owner: embedServer.hasToken,
      info: embedServer.hasToken ? { model: "bge-m3", dim: 1024, documents: 136, chunks: 1840, chats: 0 } : null,
      error: null,
      machine: "DESKTOP-MOCK",
      sharedServices: services.filter((x) => x.shared).length,
    }),
    shareService: async (sid, shared) => {
      await wait(500);
      const sv = services.find((x) => x.id === sid);
      if (!sv) throw { code: "not_found", message: "ไม่พบ service นี้" };
      if (shared && !embedServer.hasToken) throw { code: "not_owner", message: "เครื่องนี้ไม่ใช่เจ้าของเซิร์ฟเวอร์ — แชร์หรือสร้างคีย์ได้เฉพาะเครื่องที่ตั้งค่าด้วยลิงก์ตั้งค่าของผู้ดูแล" };
      sv.shared = shared;
      emit("services-changed", null);
      if (shared) setTimeout(() => emit("team-sync", { serviceId: sid, uploaded: 3, deleted: 0, unchanged: 0, files: 3, tooLarge: 0, duplicates: [{ file: "ระเบียบลา (1).pdf", sameAs: "ระเบียบลา.pdf", from: "PC-HR01" }], error: null }), 800);
      return shared ? `docask://join?url=https%3A%2F%2Fmock.trycloudflare.com&service=${sid}&key=mockkey${Date.now()}&name=${encodeURIComponent(sv.name)}` : null;
    },
    serviceInvite: async (sid) => `docask://join?url=https%3A%2F%2Fmock.trycloudflare.com&service=${sid}&key=mockkey0123456789&name=x`,
    rotateServiceKey: async (sid) => { await wait(400); return `docask://join?url=https%3A%2F%2Fmock.trycloudflare.com&service=${sid}&key=mockkey${Date.now()}&name=x`; },
    leaveService: async (sid) => { const i = services.findIndex((x) => x.id === sid); if (i >= 0) services.splice(i, 1); emit("services-changed", null); },
    teamSyncNow: async () => { setTimeout(() => emit("team-sync", { serviceId: services[0].id, uploaded: 1, deleted: 0, unchanged: 6, files: 1, tooLarge: 0, duplicates: [], error: null }), 600); },
    connectPending: async () => null,
    connectPaste: async (link) => {
      const m = /^docask:\/\/connect\/?\?(.*)$/.exec(link.trim());
      const p = new URLSearchParams(m?.[1] ?? "");
      const url = p.get("url") ?? "";
      if (!m || !url.startsWith("https://") || (p.get("token") ?? "").length < 16) throw { code: "invalid_link", message: "ลิงก์ตั้งค่าไม่ถูกต้อง — ขอลิงก์ใหม่จากผู้ดูแลเซิร์ฟเวอร์" };
      const info = { kind: "connect" as const, host: new URL(url).host, url, serviceName: null };
      pendingLink = { url, token: p.get("token")! };
      emit("connect-link", info);
      return info;
    },
    connectApply: async () => {
      await wait(800);
      if (!pendingLink) throw { code: "invalid", message: "ไม่มีลิงก์ที่รอเชื่อมต่อ — กดลิงก์อีกครั้ง" };
      embedServer = { ...embedServer, url: pendingLink.url, hasToken: true, owner: true, tokenLast4: pendingLink.token.slice(-4) };
      pendingLink = null;
      settings = { ...settings, embeddingModel: "server:bge-m3" };
      return { team: { owner: true, info: { model: "bge-m3", dim: 1024, documents: 136, chunks: 1840, chats: 0 }, error: null, machine: "DESKTOP-MOCK", sharedServices: 0 }, service: null };
    },
    connectDiscard: async () => { pendingLink = null; },
    reindexAll: async () => {},
    wipeAllData: async () => { try { localStorage.removeItem("docask-mock-settings"); } catch { /* ignore */ } location.reload(); },
    ocrStatus: async () => ({ available: true, enabled: settings.ocrEnabled }),
    rerankStatus: async () => ({ ...reranker }),
    downloadReranker: async () => {
      const total = 118.6e6;
      let got = 0;
      const t = setInterval(() => {
        got = Math.min(total, got + total / 8);
        const done = got >= total;
        if (done) { clearInterval(t); reranker = { ...reranker, ready: true, sizeBytes: total }; }
        emit("embed-download", { model: reranker.model, file: done ? "" : "onnx/model_quantized.onnx", downloaded: got, total, done, error: null });
      }, 250);
    },
    useRerankerFolder: async (folder) => (reranker = { ...reranker, ready: true, path: folder, sizeBytes: 118.6e6 }),
    checkUpdate: async () => {
      await wait(500);
      if (!settings.updateUrl) throw { code: "update_no_url", message: "ยังไม่ได้ตั้ง URL อัปเดต — ไปที่ ตั้งค่า › เกี่ยวกับ" };
      return updateAvailable
        ? { available: true, currentVersion: "0.1.0", version: "0.2.0", notes: "- ค้นเอกสารเร็วขึ้น\n- แก้การอ่าน PDF ภาษาไทย", date: "2026-11-20" }
        : { available: false, currentVersion: "0.1.0", version: null, notes: null, date: null };
    },
    installUpdate: async () => {
      const total = 9_500_000;
      for (let d = 0; d <= total; d += total / 15) {
        await wait(120);
        emit("update-progress", { downloaded: d, total, done: false });
      }
      emit("update-progress", { downloaded: total, total, done: true });
      await wait(600);
      location.reload();
    },
    pickFolder: async () => "D:\\Docs\\ตัวอย่าง",
    pickFiles: async () => ["D:\\Docs\\เอกสารใหม่.pdf"],
    savePastedImage: async (_bytes, ext) => `D:\\paste\\วางรูป-${Date.now().toString(36)}.${ext}`,
    openUrl: async (url) => { window.open(url, "_blank", "noopener"); },
    undoCodeChanges: async () => ({ restored: 1, deleted: 1 }),
    exportAnswer: async (_content, format, suggestedName) => `D:\\Downloads\\${suggestedName}.${format}`,
    resolveCodePermission: async () => {},
    openProjectFolder: async () => {},
    openInEditor: async () => {},
    pickZip: async () => "C:\\Users\\me\\Downloads\\DocAsk-HR-นโยบาย.zip",
    pickJson: async () => "C:\\Users\\me\\AppData\\Roaming\\Code\\User\\chatLanguageModels.json",
    on: async (event, cb) => {
      let set = listeners.get(event);
      if (!set) listeners.set(event, (set = new Set()));
      set.add(cb as Listener);
      return () => set!.delete(cb as Listener);
    },
  };

  // dev helper: toggle simulated VPN loss from the console
  (window as unknown as { docaskMock: object }).docaskMock = {
    update(on: boolean) { updateAvailable = on; },
    vpn(on: boolean) {
      status = on ? { state: "ok", message: null, checkedAt: now() } : { state: "unreachable", message: errorText(0, ""), checkedAt: now() };
      emit("gateway-status", status);
    },
  };

  return backend;
}

/** SVG stand-ins for pictures kept from documents (mock only). */
function mockPicture(id: number): string {
  const svg = id === 1
    ? `<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400"><rect width="640" height="400" fill="#eef2ff"/><rect x="0" y="0" width="640" height="44" fill="#1F4FD1"/><text x="20" y="29" font-size="18" fill="#fff" font-family="sans-serif">ระบบลางาน · ยื่นใบลา</text><text x="40" y="100" font-size="16" fill="#333" font-family="sans-serif">ประเภทการลา: ลาพักร้อน</text><rect x="40" y="120" width="300" height="36" rx="6" fill="#fff" stroke="#99a"/><text x="40" y="200" font-size="16" fill="#333" font-family="sans-serif">วันที่เริ่ม – วันที่สิ้นสุด</text><rect x="40" y="220" width="300" height="36" rx="6" fill="#fff" stroke="#99a"/><rect x="40" y="300" width="140" height="44" rx="8" fill="#1F4FD1"/><text x="70" y="328" font-size="16" fill="#fff" font-family="sans-serif">ส่งคำขอ</text></svg>`
    : `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="480"><rect width="480" height="480" fill="#f8fafc"/><g font-family="sans-serif" font-size="16" fill="#111"><rect x="140" y="30" width="200" height="56" rx="10" fill="#dbeafe"/><text x="190" y="64">พนักงานยื่นใบลา</text><rect x="140" y="170" width="200" height="56" rx="10" fill="#fef3c7"/><text x="170" y="204">หัวหน้าอนุมัติ</text><rect x="140" y="310" width="200" height="56" rx="10" fill="#dcfce7"/><text x="185" y="344">HR บันทึกวันลา</text></g><path d="M240 86v84M240 226v84" stroke="#555" stroke-width="3"/></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

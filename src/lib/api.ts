// Thin wrapper over Tauri invoke/listen. Falls back to an in-memory mock when the
// page is not running inside Tauri, or when built with DOCASK_MOCK=1.
// The frontend never sees the API key — only hasKey + last 4 chars.

import type {
  KnowledgeDraft,
  KnowledgeDuplicate,
  NoteToHide,
  KnowledgeInfo,
  NewNote,
  AppError,
  AppInfo,
  AskRequest,
  AskStarted,
  Chat,
  ChatDelta,
  ChatChanges,
  ChatPlan,
  CodePermissionRequest,
  QueryTable,
  ServiceDatabases,
  ChatDone,
  ChatSources,
  ChatStep,
  UndoResult,
  DocItem,
  DownloadProgress,
  EmbeddingModelId,
  EmbeddingTest,
  EmbedServerInfo,
  EmbedServerTest,
  TeamStatus,
  TeamSync,
  ConnectLinkInfo,
  ConnectResult,
  ExportResult,
  ExportFormat,
  ShareProgress,
  EmbeddingStatus,
  GatewayInfo,
  GatewayStatus,
  ProviderOption,
  KeyUsage,
  KeyActivity,
  ImageInfo,
  IndexProgress,
  Message,
  ModelConfig,
  RerankStatus,
  Service,
  ServiceStats,
  Settings,
  Source,
  TestResult,
  UpdateInfo,
  UpdateProgress,
} from "./types";
import { createMockBackend } from "./mock";



export interface EventMap {
  "chat-delta": ChatDelta;
  "chat-sources": ChatSources;
  /** one activity line from the agentic gather step, emitted live each round */
  "chat-step": ChatStep;
  /** the coding agent's changeset (files created/modified this turn) */
  "chat-changes": ChatChanges;
  /** the coding agent's plan checklist, emitted live as it progresses */
  "chat-plan": ChatPlan;
  /** the coding agent asks to read a file outside the project folder */
  "code-permission-request": CodePermissionRequest;
  "chat-done": ChatDone;
  "chat-error": { requestId: string; chatId: string; error: AppError };
  "index-progress": IndexProgress;
  "gateway-test-result": TestResult;
  "embed-download": DownloadProgress;
  "gateway-status": GatewayStatus;
  "services-changed": null;
  "update-progress": UpdateProgress;
  "share-progress": ShareProgress;
  /** the embedding server was down; this question was embedded on this PC instead */
  "embed-fallback": string;
  /** one service synced to the team database (or failed) */
  "team-sync": TeamSync;
  "connect-link": ConnectLinkInfo;
  "connect-error": string;
  /** characters of the knowledge draft written so far */
  "knowledge-progress": number;
  "knowledge-duplicate": KnowledgeDuplicate;
}

export type EventName = keyof EventMap;
export type Unlisten = () => void;

export interface NewService {
  name: string;
  code: string;
  color: string;
  folders: string[];
  model: string;
  effort: Service["effort"];
  topK: number;
  systemPrompt: string;
}

export interface Backend {
  mock: boolean;
  appInfo(): Promise<AppInfo>;
  // settings
  getSettings(): Promise<Settings>;
  /** started by Windows at sign-in (Run key, this user) */
  getAutostart(): Promise<boolean>;
  setAutostart(enabled: boolean): Promise<boolean>;
  saveSettings(s: Settings): Promise<Settings>;
  // gateway + key
  listProviders(): Promise<ProviderOption[]>;
  getGateway(): Promise<GatewayInfo>;
  setProvider(provider: string, url?: string): Promise<GatewayInfo>;
  setGatewayUrl(url: string): Promise<GatewayInfo>;
  saveApiKey(key: string): Promise<GatewayInfo>;
  /** Claude plan OAuth (BotAsk-style): returns authorize URL (listener only). */
  beginClaudeSignIn(): Promise<string>;
  /** Wait for browser redirect, store plan token, return gateway. */
  finishClaudeSignIn(): Promise<GatewayInfo>;
  /** Listen first, then open system browser, then store plan token. */
  signInClaudePlan(): Promise<GatewayInfo>;
  cancelClaudeSignIn(): Promise<void>;
  removeProvider(): Promise<void>;
  gatewayStatus(): Promise<GatewayStatus>;
  checkGateway(): Promise<GatewayStatus>;
  gatewayKeyUsage(): Promise<KeyUsage | null>;
  gatewayKeyActivity(startDate: string, endDate: string): Promise<KeyActivity | null>;
  // models
  listModels(): Promise<ModelConfig[]>;
  saveModels(models: ModelConfig[]): Promise<ModelConfig[]>;
  /** Replace models with the live `/v1/models` list from the connected provider. */
  refreshProviderModels(): Promise<ModelConfig[]>;
  importVsCodeModels(path: string): Promise<ModelConfig[]>;
  testModels(models?: string[]): Promise<TestResult[]>;
  // services
  listServices(): Promise<Service[]>;
  serviceStats(): Promise<ServiceStats[]>;
  createService(s: NewService): Promise<Service>;
  updateService(s: Service): Promise<Service>;
  deleteService(id: string, deleteChats: boolean): Promise<void>;
  /** real databases of a service (this PC only) */
  serviceDatabases(serviceId: string): Promise<ServiceDatabases>;
  saveServiceDatabases(serviceId: string, data: ServiceDatabases): Promise<ServiceDatabases>;
  /** check a query; returns the read-only, row-limited text to run */
  prepareQuery(serviceId: string, databaseId: string, sql: string): Promise<string>;
  parseQueryResult(serviceId: string, databaseId: string, text: string): Promise<QueryTable>;
  listDocuments(serviceId: string): Promise<DocItem[]>;
  addDocuments(serviceId: string, paths: string[]): Promise<void>;
  removeDocument(serviceId: string, docId: number): Promise<void>;
  restoreDocument(serviceId: string, path: string): Promise<Service>;
  sourceImages(src: Source): Promise<ImageInfo[]>;
  imageData(serviceId: string, id: number): Promise<string>;
  reindexService(serviceId: string, full: boolean): Promise<void>;
  cancelIndex(serviceId: string): Promise<void>;
  /** one .zip with the index and the documents */
  exportServiceZip(serviceId: string, destDir: string): Promise<ExportResult>;
  importServiceZip(zipPath: string, destDir: string, reembed: boolean): Promise<Service>;
  /** the files of `from` now live in `to` — follow them without re-indexing */
  moveServiceFolder(serviceId: string, from: string, to: string): Promise<Service>;
  // chats
  /** `mode` picks the floating menu when serviceId is null: "chat" (general) or "code" (coding) */
  listChats(serviceId: string | null, query: string, mode?: "chat" | "code"): Promise<Chat[]>;
  getChat(chatId: string): Promise<Chat>;
  getMessages(chatId: string): Promise<Message[]>;
  renameChat(chatId: string, title: string): Promise<Chat>;
  deleteChat(chatId: string): Promise<void>;
  deleteAllChats(): Promise<void>;
  ask(req: AskRequest): Promise<AskStarted>;
  /** save an image pasted into a general chat to a temp file; returns its path */
  savePastedImage(bytes: Uint8Array, ext: string): Promise<string>;
  /** open a web source (http/https) in the system default browser */
  openUrl(url: string): Promise<void>;
  /** save an answer as a file (md/txt/csv/xlsx) via a Save dialog; returns the path saved, or null if cancelled */
  exportAnswer(content: string, format: ExportFormat, suggestedName: string): Promise<string | null>;
  /** undo the files a coding turn changed (restore originals, delete created files) */
  undoCodeChanges(chatId: string, messageId: number): Promise<UndoResult>;
  /** answer an "allow reading this outside file?" prompt from the coding agent */
  resolveCodePermission(requestId: string, allow: boolean): Promise<void>;
  /** open the coding project folder in the OS file manager */
  openProjectFolder(path: string): Promise<void>;
  /** open the coding project folder in VS Code (needs the `code` command on PATH) */
  openInEditor(path: string): Promise<void>;
  stop(requestId: string): Promise<void>;
  /** a shared document whose file is on another PC is fetched from the server first */
  openSource(path: string, serviceId?: string): Promise<void>;
  /** every original of a shared service into a folder → how many */
  downloadServiceFiles(serviceId: string, dest: string): Promise<number>;
  // knowledge notes
  knowledgeInfo(serviceId: string): Promise<KnowledgeInfo>;
  /** model writes notes from the chat (up to message `upto`); nothing saved yet */
  draftKnowledge(chatId: string, upto: number | null): Promise<KnowledgeDraft[]>;
  cancelKnowledgeDraft(): Promise<void>;
  readNote(serviceId: string, path: string): Promise<string>;
  mergeNotes(serviceId: string, a: string, b: string): Promise<KnowledgeDraft>;
  saveMergedNote(serviceId: string, date: string, note: NewNote, hide: NoteToHide[]): Promise<string>;
  keepNotesApart(a: string, b: string): Promise<void>;
  saveKnowledge(serviceId: string, chatId: string | null, date: string, notes: NewNote[]): Promise<string[]>;
  openKnowledgeFolder(serviceId: string): Promise<void>;
  // embedding
  embeddingStatus(): Promise<EmbeddingStatus>;
  downloadEmbedding(model: EmbeddingModelId): Promise<void>;
  useEmbeddingFolder(model: EmbeddingModelId, folder: string): Promise<EmbeddingStatus>;
  gatewayEmbeddingModels(): Promise<string[]>;
  testGatewayEmbedding(model: string): Promise<EmbeddingTest>;
  useGatewayEmbedding(model: string): Promise<EmbeddingStatus>;
  embedServerInfo(): Promise<EmbedServerInfo>;
  /** token: null keeps the saved one */
  setEmbedServer(url: string, token: string | null): Promise<EmbedServerInfo>;
  testEmbedServer(): Promise<EmbedServerTest>;
  useEmbedServer(model: string): Promise<EmbeddingStatus>;
  forgetEmbedServer(): Promise<EmbedServerInfo>;
  teamStatus(): Promise<TeamStatus>;
  /** on → the invite link; off → back to this PC's index (`del`: owner removes it from the server) */
  shareService(serviceId: string, shared: boolean, del?: boolean): Promise<string | null>;
  serviceInvite(serviceId: string): Promise<string>;
  rotateServiceKey(serviceId: string): Promise<string>;
  leaveService(serviceId: string): Promise<void>;
  teamSyncNow(): Promise<void>;
  connectPending(): Promise<ConnectLinkInfo | null>;
  /** a setup link pasted by hand; the token stays in Rust */
  connectPaste(link: string): Promise<ConnectLinkInfo>;
  connectApply(): Promise<ConnectResult>;
  connectDiscard(): Promise<void>;
  reindexAll(): Promise<void>;
  wipeAllData(): Promise<void>;
  // updates
  ocrStatus(): Promise<{ available: boolean; enabled: boolean }>;
  rerankStatus(): Promise<RerankStatus>;
  downloadReranker(): Promise<void>;
  useRerankerFolder(folder: string): Promise<RerankStatus>;
  checkUpdate(): Promise<UpdateInfo>;
  installUpdate(): Promise<void>;
  // dialogs
  pickFolder(): Promise<string | null>;
  pickFiles(): Promise<string[]>;
  pickZip(): Promise<string | null>;
  pickJson(): Promise<string | null>;
  // events
  on<E extends EventName>(event: E, cb: (payload: EventMap[E]) => void): Promise<Unlisten>;
}

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function toAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "message" in e) {
    const o = e as { code?: string; message: string };
    return { code: o.code ?? "unknown", message: String(o.message) };
  }
  return { code: "unknown", message: String(e) };
}

function createTauriBackend(): Backend {
  // lazy imports keep the browser/mock bundle free of Tauri internals at startup
  const core = import("@tauri-apps/api/core");
  const ev = import("@tauri-apps/api/event");
  const dialog = import("@tauri-apps/plugin-dialog");

  const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
    const { invoke } = await core;
    try {
      return await invoke<T>(cmd, args);
    } catch (e) {
      throw toAppError(e);
    }
  };

  return {
    mock: false,
    appInfo: () => call("app_info"),
    getSettings: () => call("get_settings"),
    getAutostart: () => call("get_autostart"),
    setAutostart: (enabled) => call("set_autostart", { enabled }),
    saveSettings: (settings) => call("save_settings", { settings }),
    listProviders: () => call("list_providers"),
    getGateway: () => call("get_gateway"),
    setProvider: (provider, url) => call("set_provider", { provider, url: url ?? null }),
    setGatewayUrl: (url) => call("set_gateway_url", { url }),
    saveApiKey: (key) => call("save_api_key", { key }),
    beginClaudeSignIn: () => call("begin_claude_sign_in"),
    finishClaudeSignIn: () => call("finish_claude_sign_in"),
    signInClaudePlan: () => call("sign_in_claude_plan"),
    cancelClaudeSignIn: () => call("cancel_claude_sign_in"),
    removeProvider: () => call("remove_provider"),
    gatewayStatus: () => call("gateway_status"),
    checkGateway: () => call("check_gateway"),
    gatewayKeyUsage: () => call("gateway_key_usage"),
    gatewayKeyActivity: (startDate, endDate) => call("gateway_key_activity", { startDate, endDate }),
    listModels: () => call("list_models"),
    saveModels: (models) => call("save_models", { models }),
    refreshProviderModels: () => call("refresh_provider_models"),
    importVsCodeModels: (path) => call("import_vscode_models", { path }),
    testModels: (models) => call("test_models", { models: models ?? null }),
    listServices: () => call("list_services"),
    serviceStats: () => call("service_stats"),
    createService: (service) => call("create_service", { service }),
    updateService: (service) => call("update_service", { service }),
    deleteService: (id, deleteChats) => call("delete_service", { id, deleteChats }),
    serviceDatabases: (serviceId) => call("get_service_databases", { serviceId }),
    saveServiceDatabases: (serviceId, data) => call("save_service_databases", { serviceId, data }),
    prepareQuery: (serviceId, databaseId, sql) => call("prepare_query", { serviceId, databaseId, sql }),
    parseQueryResult: (serviceId, databaseId, text) => call("parse_query_result", { serviceId, databaseId, text }),
    listDocuments: (serviceId) => call("list_documents", { serviceId }),
    addDocuments: (serviceId, paths) => call("add_documents", { serviceId, paths }),
    removeDocument: (serviceId, docId) => call("remove_document", { serviceId, docId }),
    restoreDocument: (serviceId, path) => call("restore_document", { serviceId, path }),
    sourceImages: (s) => call("source_images", { serviceId: s.serviceId, docPath: s.docPath, page: s.page, ord: s.ord }),
    imageData: (serviceId, id) => call("image_data", { serviceId, id }),
    reindexService: (serviceId, full) => call("reindex_service", { serviceId, full }),
    cancelIndex: (serviceId) => call("cancel_index", { serviceId }),
    exportServiceZip: (serviceId, destDir) => call("export_service_zip", { serviceId, destDir }),
    importServiceZip: (zipPath, destDir, reembed) => call("import_service_zip", { zipPath, destDir, reembed }),
    moveServiceFolder: (serviceId, from, to) => call("move_service_folder", { serviceId, from, to }),
    listChats: (serviceId, query, mode) => call("list_chats", { serviceId, mode: mode ?? null, query }),
    getChat: (chatId) => call("get_chat", { chatId }),
    getMessages: (chatId) => call("get_messages", { chatId }),
    renameChat: (chatId, title) => call("rename_chat", { chatId, title }),
    deleteChat: (chatId) => call("delete_chat", { chatId }),
    deleteAllChats: () => call("delete_all_chats"),
    ask: (req) => call("ask", { req: { ...req, now: new Intl.DateTimeFormat("th-TH", { dateStyle: "full", timeStyle: "short" }).format(new Date()) } }),
    savePastedImage: (bytes, ext) => call("save_pasted_image", { bytes: Array.from(bytes), ext }),
    openUrl: (url) => call("open_url", { url }),
    exportAnswer: async (content, format, suggestedName) => {
      const { save } = await dialog;
      const names: Record<ExportFormat, string> = { md: "Markdown", txt: "ข้อความ", csv: "CSV (เปิดใน Excel)", xlsx: "Excel" };
      const path = await save({ defaultPath: `${suggestedName}.${format}`, filters: [{ name: names[format], extensions: [format] }] });
      if (typeof path !== "string") return null;
      return call("export_answer", { content, format, dest: path });
    },
    undoCodeChanges: (chatId, messageId) => call("undo_code_changes", { chatId, messageId }),
    resolveCodePermission: (requestId, allow) => call("resolve_code_permission", { requestId, allow }),
    openProjectFolder: (path) => call("open_project_folder", { path }),
    openInEditor: (path) => call("open_in_editor", { path }),
    stop: (requestId) => call("stop_generation", { requestId }),
    openSource: (path, serviceId) => call("open_source_file", { path, serviceId: serviceId ?? null }),
    downloadServiceFiles: (serviceId, dest) => call("download_service_files", { serviceId, dest }),
    knowledgeInfo: (serviceId) => call("knowledge_info", { serviceId }),
    draftKnowledge: (chatId, upto) => call("draft_knowledge", { chatId, upto }),
    cancelKnowledgeDraft: () => call("cancel_knowledge_draft"),
    readNote: (serviceId, path) => call("read_note", { serviceId, path }),
    mergeNotes: (serviceId, a, b) => call("merge_notes", { serviceId, a, b }),
    saveMergedNote: (serviceId, date, note, hide) => call("save_merged_note", { serviceId, date, note, hide }),
    keepNotesApart: (a, b) => call("keep_notes_apart", { a, b }),
    saveKnowledge: (serviceId, chatId, date, notes) => call("save_knowledge", { serviceId, chatId, date, notes }),
    openKnowledgeFolder: (serviceId) => call("open_knowledge_folder", { serviceId }),
    embeddingStatus: () => call("embedding_status"),
    downloadEmbedding: (model) => call("download_embedding", { model }),
    useEmbeddingFolder: (model, folder) => call("use_embedding_folder", { model, folder }),
    gatewayEmbeddingModels: () => call("gateway_embedding_models"),
    testGatewayEmbedding: (model) => call("test_gateway_embedding", { model }),
    useGatewayEmbedding: (model) => call("use_gateway_embedding", { model }),
    embedServerInfo: () => call("embed_server_info"),
    setEmbedServer: (url, token) => call("set_embed_server", { url, token }),
    testEmbedServer: () => call("test_embed_server"),
    useEmbedServer: (model) => call("use_embed_server", { model }),
    forgetEmbedServer: () => call("forget_embed_server"),
    teamStatus: () => call("team_status"),
    shareService: (serviceId, shared, del) => call("share_service", { serviceId, shared, delete: del ?? false }),
    serviceInvite: (serviceId) => call("service_invite", { serviceId }),
    rotateServiceKey: (serviceId) => call("rotate_service_key", { serviceId }),
    leaveService: (serviceId) => call("leave_service", { serviceId }),
    teamSyncNow: () => call("team_sync_now"),
    connectPending: () => call("connect_pending"),
    connectPaste: (link) => call("connect_paste", { link }),
    connectApply: () => call("connect_apply"),
    connectDiscard: () => call("connect_discard"),
    reindexAll: () => call("reindex_all"),
    wipeAllData: () => call("wipe_all_data"),
    ocrStatus: () => call("ocr_status"),
    rerankStatus: () => call("rerank_status"),
    downloadReranker: () => call("download_reranker"),
    useRerankerFolder: (folder) => call("use_reranker_folder", { folder }),
    checkUpdate: () => call("check_update"),
    installUpdate: () => call("install_update"),
    pickFolder: async () => {
      const { open } = await dialog;
      const r = await open({ directory: true, multiple: false });
      return typeof r === "string" ? r : null;
    },
    pickFiles: async () => {
      const { open } = await dialog;
      const r = await open({
        multiple: true,
        filters: [{ name: "เอกสารและรูปภาพ", extensions: ["pdf", "docx", "pptx", "xlsx", "xlsm", "xls", "ods", "csv", "tsv", "txt", "md", "sql", "png", "jpg", "jpeg", "bmp", "webp", "tif", "tiff"] }],
      });
      if (!r) return [];
      return Array.isArray(r) ? r : [r];
    },
    pickZip: async () => {
      const { open } = await dialog;
      const r = await open({ multiple: false, filters: [{ name: "Service ที่ส่งออกจาก DocAsk", extensions: ["zip"] }] });
      return typeof r === "string" ? r : null;
    },
    pickJson: async () => {
      const { open } = await dialog;
      const r = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
      return typeof r === "string" ? r : null;
    },
    on: async (event, cb) => {
      const { listen } = await ev;
      return listen(event, (e) => cb(e.payload as never));
    },
  };
}

export const api: Backend = !inTauri() || __DOCASK_MOCK__ ? createMockBackend() : createTauriBackend();

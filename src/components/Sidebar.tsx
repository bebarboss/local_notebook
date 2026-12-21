import { useEffect, useState } from "react";
import { MoreHorizontal, Plus, Search, Settings as SettingsIcon, Pencil, Trash2, BookMarked, MessageCircle, FileText, Code2 } from "lucide-react";
import { api } from "../lib/api";
import type { Chat, KeyUsage } from "../lib/types";
import { th } from "../i18n/th";
import { initials, useApp } from "../state";
import { StatusPill } from "./StatusPill";
import { KnowledgeDialog } from "./KnowledgeDialog";
import { ConfirmDialog, Logo, Modal, Skeleton, usePopover } from "./ui";

const money = (n: number) => `$${n.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: n < 1 ? 4 : 2 })}`;
function fmtDate(s: string): string {
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? s : d.toLocaleDateString("th-TH", { day: "numeric", month: "short", year: "numeric" });
}

/** Compact "Key usage" chip in the sidebar: spend/budget + a thin bar, with details on hover.
 *  Hidden when there's no key or the gateway doesn't report usage. Click → Settings › Gateway. */
function KeyUsageWidget() {
  const { go, gateway } = useApp();
  const [u, setU] = useState<KeyUsage | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () => api.gatewayKeyUsage().then((r) => alive && setU(r)).catch(() => alive && setU(null));
    load();
    const t = setInterval(load, 180_000);
    return () => { alive = false; clearInterval(t); };
  }, [gateway.state]);
  if (!u || (u.spend == null && u.maxBudget == null)) return null;
  const spend = u.spend ?? 0;
  const pct = u.maxBudget && u.maxBudget > 0 ? Math.min(1, spend / u.maxBudget) : null;
  const tip = [
    u.budgetResetAt ? `งบรีเซ็ต ${fmtDate(u.budgetResetAt)}` : null,
    u.rpmLimit != null ? `${u.rpmLimit.toLocaleString("th-TH")} ครั้ง/นาที` : null,
    u.tpmLimit != null ? `${u.tpmLimit.toLocaleString("th-TH")} token/นาที` : null,
    u.models.length ? `${u.models.length} โมเดล` : null,
    u.keyAlias,
  ].filter(Boolean).join(" · ");
  return (
    <button className="usage-chip" title={tip || undefined} onClick={() => go({ name: "settings", section: "usage" })} aria-label="การใช้งานของ Key">
      <div className="usage-chip-top">
        <span>การใช้งาน Key</span>
        <span className="usage-chip-val">{money(spend)}{u.maxBudget != null ? ` / ${money(u.maxBudget)}` : ""}</span>
      </div>
      {pct != null && <div className="usage-bar"><div style={{ width: `${Math.round(pct * 100)}%` }} /></div>}
    </button>
  );
}

export function Sidebar({ open, onNavigate }: { open: boolean; onNavigate: () => void }) {
  const app = useApp();
  const { services, stats, page, go, appMode, setAppMode, activeServiceId, setActiveServiceId, settings, gateway, chatsVersion } = app;
  const active = services.find((s) => s.id === activeServiceId) ?? null;
  const generalMode = appMode === "chat";
  const codeMode = appMode === "code";
  const floating = generalMode || codeMode; // not tied to a service
  const [chats, setChats] = useState<Chat[] | null>(null);
  const [query, setQuery] = useState("");
  const [renaming, setRenaming] = useState<Chat | null>(null);
  const [noting, setNoting] = useState<Chat | null>(null);
  const [deleting, setDeleting] = useState<Chat | null>(null);

  useEffect(() => {
    // floating modes list their own chats (chat/code); docs mode lists the active service's chats
    if (!floating && !active) { setChats([]); return; }
    let alive = true;
    setChats(null);
    const t = setTimeout(() => {
      const p = floating ? api.listChats(null, query, codeMode ? "code" : "chat") : api.listChats(active!.id, query);
      p.then((c) => alive && setChats(c)).catch(() => alive && setChats([]));
    }, query ? 200 : 0);
    return () => { alive = false; clearTimeout(t); };
  }, [floating, codeMode, active, query, chatsVersion]);

  const openChat = page.name === "chat" ? page.chatId : null;

  const nav = (fn: () => void) => () => { fn(); onNavigate(); };

  return (
    <aside className={`sidebar${open ? " open" : ""}`} aria-label="เมนูหลัก">
      <Logo />

      {/* top-left mode switcher — like Claude desktop's Claude ↔ Claude Code */}
      <div className="mode-switch" role="tablist" aria-label="โหมดการใช้งาน">
        <button
          role="tab"
          aria-selected={generalMode}
          aria-label="คุยทั่วไป"
          title="คุยทั่วไป"
          className={`mode-tab${generalMode ? " on on-chat" : ""}`}
          onClick={nav(() => { setAppMode("chat"); go({ name: "general" }); })}
        >
          <MessageCircle size={17} strokeWidth={2.2} aria-hidden="true" />
        </button>
        <button
          role="tab"
          aria-selected={codeMode}
          aria-label="เขียนโค้ด"
          title="เขียนโค้ด"
          className={`mode-tab${codeMode ? " on on-code" : ""}`}
          onClick={nav(() => { setAppMode("code"); go({ name: "code" }); })}
        >
          <Code2 size={17} strokeWidth={2.2} aria-hidden="true" />
        </button>
        <button
          role="tab"
          aria-selected={appMode === "docs"}
          aria-label="เอกสาร"
          title="เอกสาร"
          className={`mode-tab${appMode === "docs" ? " on on-docs" : ""}`}
          onClick={nav(() => { setAppMode("docs"); go({ name: "newchat" }); })}
        >
          <FileText size={17} strokeWidth={2.2} aria-hidden="true" />
        </button>
      </div>

      {floating ? (
        <button
          className={`nav-item nav-new${page.name === (codeMode ? "code" : "general") ? " selected" : ""}`}
          onClick={nav(() => go({ name: codeMode ? "code" : "general" }))}
        >
          <span className="plus" aria-hidden="true"><Plus size={14} strokeWidth={2.4} /></span>
          {codeMode ? "เริ่มเขียนโค้ดใหม่" : "เริ่มคุยใหม่"}
        </button>
      ) : (
          <button
            className={`nav-item nav-new${page.name === "newchat" ? " selected" : ""}`}
            onClick={nav(() => go({ name: "newchat" }))}
          >
            <span className="plus" aria-hidden="true"><Plus size={14} strokeWidth={2.4} /></span>
            {th.newChat}
          </button>
      )}

      <div className="side-scroll">
      {!floating && (
        <>
          <div className="side-head">
            <span>{th.service}</span>
            <button className="link-btn" onClick={nav(() => go({ name: "services" }))}>{th.manage}</button>
          </div>
          {services.length === 0 && (
            <button className="nav-item" onClick={nav(() => go({ name: "services" }))} style={{ color: "var(--accent-text)" }}>
              <Plus size={16} strokeWidth={1.8} aria-hidden="true" /> สร้าง service แรก
            </button>
          )}
          {services.map((s) => (
            <button
              key={s.id}
              className={`nav-item${s.id === activeServiceId ? " selected" : ""}`}
              aria-current={s.id === activeServiceId ? "true" : undefined}
              onClick={() => {
                setActiveServiceId(s.id);
                if (page.name === "chat") { /* stay; list below changes */ }
              }}
            >
              <span className="swatch" style={{ background: s.color }} aria-hidden="true" />
              <span className="ellipsis" style={{ flex: 1 }}>{s.name}</span>
              <span style={{ fontSize: 12, color: s.id === activeServiceId ? undefined : "var(--muted)" }}>{stats[s.id]?.documents ?? 0}</span>
            </button>
          ))}
        </>
      )}

      {(floating || active) && (
        <>
          <div className="side-head" style={{ paddingTop: 16 }}>
            <span className="ellipsis">{codeMode ? "โค้ดล่าสุด" : generalMode ? "แชตล่าสุด" : th.recentIn(active!.code)}</span>
          </div>
          <label style={{ position: "relative", margin: "2px 0 4px" }}>
            <span className="sr-only">{th.searchChats}</span>
            <Search size={14} aria-hidden="true" style={{ position: "absolute", left: 10, top: 11, color: "var(--muted)" }} />
            <input className="input" style={{ minHeight: 36, padding: "6px 10px 6px 30px", fontSize: 13, background: "var(--surface)" }} placeholder={th.searchChats} value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
          {chats === null && <div style={{ display: "flex", flexDirection: "column", gap: 6, padding: "4px 10px" }}><Skeleton /><Skeleton w="80%" /><Skeleton w="60%" /></div>}
          {chats?.length === 0 && <span style={{ fontSize: 12, color: "var(--muted)", padding: "4px 10px" }}>{query ? "ไม่พบแชตที่ค้นหา" : codeMode ? "ยังไม่มีแชตเขียนโค้ด" : generalMode ? "ยังไม่มีแชต" : th.noChats}</span>}
          {chats?.map((c) => (
            <ChatRow key={c.id} chat={c} general={floating} open={c.id === openChat} onOpen={nav(() => go({ name: "chat", chatId: c.id }))} onRename={() => setRenaming(c)} onDelete={() => setDeleting(c)} onKnowledge={() => setNoting(c)} />
          ))}
        </>
      )}

      </div>

      <KeyUsageWidget />

      <div className="side-foot">
        <span className="avatar" aria-hidden="true">{initials(settings.userName || "ผู้ใช้")}</span>
        <div style={{ display: "flex", flexDirection: "column", gap: 1, minWidth: 0, flex: 1 }}>
          <span className="ellipsis" style={{ fontSize: 13, fontWeight: 600 }}>{settings.userName || "ผู้ใช้"}</span>
          <StatusPill status={gateway} />
        </div>
        <button className="icon-btn" aria-label={th.settings} onClick={nav(() => go({ name: "settings" }))}>
          <SettingsIcon size={18} strokeWidth={1.8} />
        </button>
      </div>

      {renaming && <RenameDialog chat={renaming} onClose={() => setRenaming(null)} />}
      {noting && noting.serviceId && <KnowledgeDialog chatId={noting.id} serviceId={noting.serviceId} upto={null} onClose={() => setNoting(null)} />}
      {deleting && (
        <ConfirmDialog
          title="ลบแชตนี้?"
          body={<>แชต "<b>{deleting.title}</b>" จะถูกลบออกจากเครื่องนี้ถาวร</>}
          confirmLabel={th.delete}
          danger
          onCancel={() => setDeleting(null)}
          onConfirm={async () => {
            await api.deleteChat(deleting.id);
            if (openChat === deleting.id) go({ name: codeMode ? "code" : generalMode ? "general" : "newchat" });
            setDeleting(null);
            app.bumpChats();
          }}
        />
      )}
    </aside>
  );
}

/** The chat list scrolls, so the menu of the last visible row would open out of sight. */
const showMenu = (el: HTMLElement | null) => el?.scrollIntoView({ block: "nearest" });

function ChatRow({ chat, general, open, onOpen, onRename, onDelete, onKnowledge }: { chat: Chat; general?: boolean; open: boolean; onOpen: () => void; onRename: () => void; onDelete: () => void; onKnowledge: () => void }) {
  const pop = usePopover();
  return (
    <div className="chat-row" ref={pop.ref} onContextMenu={(e) => { e.preventDefault(); pop.setOpen(true); }}>
      <button className={`nav-item${open ? " open" : ""}`} onClick={onOpen} aria-current={open ? "page" : undefined}>
        <span className="ellipsis">{chat.title}</span>
      </button>
      <button className="icon-btn row-menu" aria-label={`ตัวเลือกของแชต ${chat.title}`} aria-haspopup="menu" aria-expanded={pop.open} onClick={() => pop.setOpen(!pop.open)}>
        <MoreHorizontal size={16} strokeWidth={1.8} />
      </button>
      {pop.open && (
        <div className="popover" role="menu" style={{ right: 0, top: 36 }} ref={showMenu}>
          <button role="menuitem" className="menu-item" onClick={() => { pop.setOpen(false); onRename(); }}><Pencil size={14} strokeWidth={1.8} aria-hidden="true" />{th.rename}</button>
          {!general && <button role="menuitem" className="menu-item" onClick={() => { pop.setOpen(false); onKnowledge(); }}><BookMarked size={14} strokeWidth={1.8} aria-hidden="true" />บันทึกเป็นความรู้…</button>}
          <button role="menuitem" className="menu-item danger" onClick={() => { pop.setOpen(false); onDelete(); }}><Trash2 size={14} strokeWidth={1.8} aria-hidden="true" />{th.delete}</button>
        </div>
      )}
    </div>
  );
}

function RenameDialog({ chat, onClose }: { chat: Chat; onClose: () => void }) {
  const app = useApp();
  const [title, setTitle] = useState(chat.title);
  return (
    <Modal title="เปลี่ยนชื่อแชต" onClose={onClose} width={440}>
      <form
        style={{ display: "flex", flexDirection: "column", gap: 16 }}
        onSubmit={async (e) => {
          e.preventDefault();
          if (!title.trim()) return;
          await api.renameChat(chat.id, title.trim());
          app.bumpChats();
          onClose();
        }}
      >
        <div className="field">
          <label htmlFor="chat-title">ชื่อแชต</label>
          <input id="chat-title" className="input" value={title} maxLength={120} onChange={(e) => setTitle(e.target.value)} />
        </div>
        <div className="modal-actions">
          <button type="button" className="btn btn-lg" onClick={onClose}>{th.cancel}</button>
          <button type="submit" className="btn btn-lg btn-primary" disabled={!title.trim()}>{th.save}</button>
        </div>
      </form>
    </Modal>
  );
}

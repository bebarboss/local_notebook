import { th } from "../i18n/th";
import type { ProviderOption } from "./types";

/** The URL to put in the box when a provider is picked: the saved one if it is the provider in use. */
export function urlForProvider(p: ProviderOption, current: { provider: string; url: string }): string {
  if (p.urlLocked) return p.defaultUrl;
  return (p.id === current.provider && current.url) || p.defaultUrl;
}

/** Why a typed Gateway URL can't be used, or null. The backend validates again. */
export function gatewayUrlError(p: ProviderOption | undefined, url: string): string | null {
  if (!p || p.urlLocked) return null;
  const u = url.trim();
  if (!u || u === "https://") return "กรุณาใส่ Gateway URL";
  const localOk = p.id === "openai-compatible" || p.id === "cloudflare";
  if (/^https:\/\/[^\s/]+/i.test(u) || (localOk && /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?/i.test(u))) return null;
  return localOk ? "URL ต้องเป็น https://… หรือ http://127.0.0.1 สำหรับ endpoint ในเครื่อง" : "Gateway URL ต้องขึ้นต้นด้วย https://";
}

/** Gateway error text per SPEC §3.3. status 0 = network / VPN. */
export function errorText(status: number, serverMessage: string): string {
  switch (status) {
    case 0: return th.err.unreachable;
    case 401: return th.err.e401;
    case 403: return th.err.e403;
    case 404: return th.err.e404;
    case 429: return th.err.e429;
    default: return `HTTP ${status}: ${redact(serverMessage)}`;
  }
}

/** Defense in depth — the backend already redacts. */
export function redact(s: string): string {
  return s.replace(/sk-[A-Za-z0-9_\-.]{2,}/g, "sk-***");
}

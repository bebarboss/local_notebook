// Minimal, safe markdown subset for answers: paragraphs, **bold**, `code`, ```fences```,
// bullet / numbered lists, | tables |, and [n] citations rendered as CitationChip. No raw HTML.
import { Fragment, useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";
import type { Source } from "../lib/types";
import { CitationChip } from "./CitationChip";
import { BlockImages } from "./SourceImages";
import { QueryRun, RunButton } from "./QueryRun";

// SQL keywords (upper-case) lit up in a code block. Not exhaustive — enough for the SELECT/DDL/DML
// and PeopleSoft-style queries that show up in answers; anything not here stays plain text.
const SQL_KEYWORDS = new Set([
  "SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "NULL", "IS", "IN", "LIKE", "BETWEEN", "EXISTS",
  "ORDER", "BY", "GROUP", "HAVING", "LIMIT", "OFFSET", "DISTINCT", "AS", "ON", "USING", "TOP",
  "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "OUTER", "CROSS", "UNION", "ALL", "INTERSECT", "EXCEPT",
  "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "MERGE",
  "CREATE", "ALTER", "DROP", "TRUNCATE", "TABLE", "VIEW", "INDEX", "SEQUENCE", "TRIGGER", "PROCEDURE", "FUNCTION",
  "PRIMARY", "FOREIGN", "KEY", "REFERENCES", "CONSTRAINT", "UNIQUE", "CHECK", "DEFAULT",
  "CASE", "WHEN", "THEN", "ELSE", "END", "WITH", "RECURSIVE", "OVER", "PARTITION",
  "ASC", "DESC", "COUNT", "SUM", "AVG", "MIN", "MAX", "COALESCE", "CAST", "CONVERT", "SUBSTRING", "TRIM", "NVL",
  "GRANT", "REVOKE", "COMMIT", "ROLLBACK", "BEGIN", "DECLARE", "IF", "EXEC", "EXECUTE",
  "INT", "INTEGER", "BIGINT", "SMALLINT", "NUMERIC", "DECIMAL", "FLOAT", "REAL", "DOUBLE",
  "VARCHAR", "VARCHAR2", "CHAR", "NVARCHAR", "TEXT", "DATE", "DATETIME", "TIMESTAMP", "TIME", "BOOLEAN", "BLOB", "CLOB",
]);

// Treat a fenced block as SQL when it says so, or (no language given) when it clearly starts a query.
const SQL_HINT = /\bSELECT\b[\s\S]*\bFROM\b|^\s*(?:INSERT\s+INTO|UPDATE\b|DELETE\s+FROM|CREATE\s+(?:TABLE|OR\s+REPLACE|VIEW|INDEX|PROCEDURE|FUNCTION)|ALTER\s+TABLE|DROP\s+(?:TABLE|VIEW|INDEX)|WITH\b|MERGE\b|TRUNCATE\b|GRANT\b|REVOKE\b)/i;

/** Colour a SQL string into spans: comments, '…' strings, numbers, and keywords. Builds React nodes
 *  (no innerHTML), so the code text itself is never interpreted. Non-keyword identifiers stay plain. */
function highlightSql(code: string): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /(--[^\n]*|\/\*[\s\S]*?\*\/)|('(?:[^']|'')*'|"(?:[^"]|"")*")|(\b\d+(?:\.\d+)?\b)|([A-Za-z_][A-Za-z0-9_$#]*)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let k = 0;
  while ((m = re.exec(code))) {
    if (m.index > last) out.push(code.slice(last, m.index));
    if (m[1]) out.push(<span className="tok-com" key={k++}>{m[1]}</span>);
    else if (m[2]) out.push(<span className="tok-str" key={k++}>{m[2]}</span>);
    else if (m[3]) out.push(<span className="tok-num" key={k++}>{m[3]}</span>);
    else out.push(SQL_KEYWORDS.has(m[4].toUpperCase()) ? <span className="tok-kw" key={k++}>{m[4]}</span> : m[4]);
    last = m.index + m[0].length;
  }
  if (last < code.length) out.push(code.slice(last));
  return out;
}

/** Code / SQL from the documents, with a copy button (copies the code only). SQL gets syntax colours. */
function CodeBlock({ text, lang }: { text: string; lang?: string }) {
  const [copied, setCopied] = useState(false);
  const [running, setRunning] = useState(false);
  const isSql = lang === "sql" || (!lang && SQL_HINT.test(text));
  return (
    <>
    <div className="code-block">
      {isSql && <RunButton onClick={() => setRunning(true)} />}
      <button
        className="icon-btn code-copy"
        aria-label={copied ? "คัดลอกแล้ว" : "คัดลอกโค้ด"}
        title={copied ? "คัดลอกแล้ว" : "คัดลอกโค้ด"}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(text);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          } catch { /* clipboard unavailable */ }
        }}
      >
        {copied ? <Check size={14} strokeWidth={1.8} /> : <Copy size={14} strokeWidth={1.8} />}
      </button>
      <pre><code className={isSql ? "lang-sql" : undefined}>{isSql ? highlightSql(text) : text}</code></pre>
    </div>
    {isSql && running && <QueryRun sql={text} onClose={() => setRunning(false)} />}
    </>
  );
}

type Align = "left" | "center" | "right" | undefined;

type Block =
  | { t: "p"; text: string }
  | { t: "code"; text: string; lang?: string }
  | { t: "ul" | "ol"; items: string[] }
  | { t: "h"; text: string }
  | { t: "table"; head: string[]; align: Align[]; rows: string[][] };

/** `| a | b |` → ["a", "b"]; a `|` inside `code` or written as `\|` stays in the cell */
function splitRow(line: string): string[] {
  let s = line.trim();
  if (s.startsWith("|")) s = s.slice(1);
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  const cells: string[] = [];
  let cur = "";
  let inCode = false;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "\\" && s[i + 1] === "|") { cur += "|"; i++; continue; }
    if (c === "`") inCode = !inCode;
    if (c === "|" && !inCode) { cells.push(cur.trim()); cur = ""; continue; }
    cur += c;
  }
  cells.push(cur.trim());
  return cells;
}

/** the `|---|:---:|` line under a table header */
function separator(line: string): Align[] | null {
  if (!line.includes("-")) return null;
  const cells = splitRow(line);
  if (!cells.every((c) => /^:?-{1,}:?$/.test(c))) return null;
  return cells.map((c) => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : c.startsWith(":") ? "left" : undefined));
}

export function parseBlocks(src: string): Block[] {
  const lines = src.replace(/\r\n/g, "\n").split("\n");
  const out: Block[] = [];
  let para: string[] = [];
  const flush = () => { if (para.length) { out.push({ t: "p", text: para.join("\n") }); para = []; } };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.trimStart().startsWith("```")) {
      flush();
      // the fence may name a language: ```sql → "sql" (used to pick syntax colours)
      const lang = line.trimStart().slice(3).trim().split(/\s+/)[0].toLowerCase() || undefined;
      const buf: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trimStart().startsWith("```")) buf.push(lines[i++]);
      out.push({ t: "code", text: buf.join("\n"), lang });
      continue;
    }
    const ul = /^\s*[-*•]\s+(.*)$/.exec(line);
    const ol = /^\s*\d+[.)]\s+(.*)$/.exec(line);
    if (ul || ol) {
      flush();
      const kind = ul ? "ul" : "ol";
      const last = out[out.length - 1];
      const item = (ul ?? ol)![1];
      if (last && last.t === kind) last.items.push(item);
      else out.push({ t: kind, items: [item] });
      continue;
    }
    // a table: a row with "|", then the |---| line
    const align = line.includes("|") && i + 1 < lines.length ? separator(lines[i + 1]) : null;
    if (align) {
      flush();
      const head = splitRow(line);
      const rows: string[][] = [];
      i += 2;
      while (i < lines.length && lines[i].includes("|") && lines[i].trim()) {
        const r = splitRow(lines[i++]);
        // ragged rows from the model: pad / cut to the header's width
        rows.push(head.map((_, j) => r[j] ?? ""));
      }
      i--;
      out.push({ t: "table", head, align: head.map((_, j) => align[j]), rows });
      continue;
    }
    const h = /^#{1,4}\s+(.*)$/.exec(line);
    if (h) { flush(); out.push({ t: "h", text: h[1] }); continue; }
    if (!line.trim()) { flush(); continue; }
    para.push(line);
  }
  flush();
  return out;
}

function inline(text: string, sources: Source[], key: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const re = /(\*\*[^*]+\*\*|`[^`]+`|\[\d{1,3}\](?:\[\d{1,3}\])*)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let k = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) nodes.push(text.slice(last, m.index));
    const tok = m[0];
    if (tok.startsWith("**")) nodes.push(<strong key={`${key}-${k++}`}>{tok.slice(2, -2)}</strong>);
    else if (tok.startsWith("`")) nodes.push(<code key={`${key}-${k++}`}>{tok.slice(1, -1)}</code>);
    else {
      for (const nm of tok.matchAll(/\[(\d{1,3})\]/g)) {
        const n = Number(nm[1]);
        nodes.push(<CitationChip key={`${key}-${k++}`} n={n} source={sources.find((s) => s.n === n)} />);
      }
    }
    last = m.index + tok.length;
  }
  if (last < text.length) nodes.push(text.slice(last));
  // keep single newlines inside a paragraph
  return nodes.flatMap((n, i): ReactNode[] =>
    typeof n === "string" ? n.split("\n").flatMap((part, j, arr): ReactNode[] => (j < arr.length - 1 ? [part, <br key={`${key}-br-${i}-${j}`} />] : [part])) : [n],
  );
}

/** The `[n]` citation numbers that appear in a block's text (code blocks carry none). */
function citeNums(b: Block): number[] {
  const text = b.t === "p" || b.t === "h" ? b.text
    : b.t === "ul" || b.t === "ol" ? b.items.join("\n")
    : b.t === "table" ? [...b.head, ...b.rows.flat()].join("\n")
    : "";
  return [...text.matchAll(/\[(\d{1,3})\]/g)].map((m) => Number(m[1]));
}

export function Markdown({ text, sources, trailing }: { text: string; sources: Source[]; trailing?: ReactNode }) {
  const blocks = parseBlocks(text);
  // each document picture shows once, under the first block that cites it — so it sits with the
  // related text, not hidden behind a citation. Grouped by page (a page's images repeat across its
  // chunks), web sources skipped (no pictures).
  const ownerBlock = new Map<string, number>();
  const repSource = new Map<string, Source>();
  blocks.forEach((b, i) => {
    for (const n of citeNums(b)) {
      const s = sources.find((x) => x.n === n);
      if (!s || s.web) continue;
      const k = s.page != null ? `${s.serviceId}|${s.docPath}|p${s.page}` : `${s.serviceId}|${s.docPath}|o${s.ord}`;
      if (!ownerBlock.has(k)) { ownerBlock.set(k, i); repSource.set(k, s); }
    }
  });
  const imagesForBlock = (i: number): Source[] =>
    [...ownerBlock.entries()].filter(([, bi]) => bi === i).map(([k]) => repSource.get(k)!);

  return (
    <div className="ai-text">
      {blocks.map((b, i) => {
        const tail = i === blocks.length - 1 ? trailing : null;
        const imgs = imagesForBlock(i);
        const after = imgs.length ? <BlockImages sources={imgs} /> : null;
        let el: ReactNode;
        switch (b.t) {
          case "p": el = <p>{inline(b.text, sources, `p${i}`)}{tail}</p>; break;
          case "h": el = <p><strong>{inline(b.text, sources, `h${i}`)}</strong>{tail}</p>; break;
          case "code": el = <><CodeBlock text={b.text} lang={b.lang} />{tail}</>; break;
          case "table": el = (
            <>
              <div className="md-table" role="region" aria-label="ตาราง" tabIndex={0}>
                <table>
                  <thead>
                    <tr>{b.head.map((c, j) => <th key={j} style={{ textAlign: b.align[j] }}>{inline(c, sources, `t${i}-h${j}`)}</th>)}</tr>
                  </thead>
                  <tbody>
                    {b.rows.map((r, ri) => (
                      <tr key={ri}>{r.map((c, j) => <td key={j} style={{ textAlign: b.align[j] }}>{inline(c, sources, `t${i}-${ri}-${j}`)}</td>)}</tr>
                    ))}
                  </tbody>
                </table>
              </div>
              {tail}
            </>
          ); break;
          default: {
            const L = b.t;
            el = (
              <L>
                {b.items.map((it, j) => <li key={j}>{inline(it, sources, `l${i}-${j}`)}{j === b.items.length - 1 ? tail : null}</li>)}
              </L>
            );
          }
        }
        return <Fragment key={i}>{el}{after}</Fragment>;
      })}
      {blocks.length === 0 && trailing}
    </div>
  );
}

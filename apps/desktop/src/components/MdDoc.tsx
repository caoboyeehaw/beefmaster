// Block markdown for the Research dump: headings, paragraphs, nested lists, tables, code fences,
// quotes, rules, **bold**, *italic*, `code`, links and images. It builds DOM nodes, never HTML
// strings, so nothing in a report can inject markup. Links show as text with the address as a
// tooltip and open in the system browser on click; images resolve only to the charts shipped
// with the report (as data URLs), so nothing loads from the network.
import { For, Match, Show, Switch, type JSX } from "solid-js";

export type Inline =
  | { k: "text"; t: string }
  | { k: "b" | "i"; c: Inline[] }
  | { k: "code"; t: string }
  | { k: "link"; c: Inline[]; href: string }
  | { k: "img"; alt: string; src: string };

export type ListItem = { c: Inline[]; sub: Block[] };
export type Block =
  | { k: "h"; level: number; c: Inline[] }
  | { k: "p"; c: Inline[] }
  | { k: "ul" | "ol"; items: ListItem[] }
  | { k: "table"; head: Inline[][]; align: ("l" | "r" | "c")[]; rows: Inline[][][] }
  | { k: "code"; lang: string; t: string }
  | { k: "quote"; c: Block[] }
  | { k: "hr" };

/** Inline spans: images, links, code, bold and italic; anything else is text. */
export function parseInline(s: string): Inline[] {
  const out: Inline[] = [];
  let text = "";
  const flush = () => { if (text) { out.push({ k: "text", t: text }); text = ""; } };
  let i = 0;
  while (i < s.length) {
    const rest = s.slice(i);
    let m: RegExpMatchArray | null;
    if ((m = rest.match(/^!\[([^\]]*)\]\(([^)\s]+)\)/))) {
      flush(); out.push({ k: "img", alt: m[1], src: m[2] }); i += m[0].length; continue;
    }
    if ((m = rest.match(/^\[([^\]]+)\]\(([^)\s]+)\)/))) {
      flush(); out.push({ k: "link", c: parseInline(m[1]), href: m[2] }); i += m[0].length; continue;
    }
    if ((m = rest.match(/^`([^`]+)`/))) {
      flush(); out.push({ k: "code", t: m[1] }); i += m[0].length; continue;
    }
    if ((m = rest.match(/^\*\*(.+?)\*\*/)) || (m = rest.match(/^__(.+?)__/))) {
      flush(); out.push({ k: "b", c: parseInline(m[1]) }); i += m[0].length; continue;
    }
    // Single * or _ only between a non-word and a non-space, so 2*3 and snake_case stay text.
    const prev = i > 0 ? s[i - 1] : " ";
    if (!/\w/.test(prev) && ((m = rest.match(/^\*([^*\s][^*]*?)\*(?!\w)/)) || (m = rest.match(/^_([^_\s][^_]*?)_(?!\w)/)))) {
      flush(); out.push({ k: "i", c: parseInline(m[1]) }); i += m[0].length; continue;
    }
    text += s[i];
    i++;
  }
  flush();
  return out;
}

const cells = (row: string) => row.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());
const isTableSep = (l: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(l);
const listRe = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/;
const indentOf = (l: string) => l.match(/^\s*/)![0].replace(/\t/g, "  ").length;

/** Parse markdown into blocks. */
export function parseMd(src: string): Block[] {
  return parseLines(src.replace(/\r\n/g, "\n").split("\n"));
}

function parseLines(lines: string[]): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const l = lines[i];
    if (!l.trim()) { i++; continue; }
    const fence = l.match(/^\s*(```|~~~)\s*([\w+-]*)/);
    if (fence) {
      const body: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith(fence[1])) body.push(lines[i++]);
      i++;
      out.push({ k: "code", lang: fence[2], t: body.join("\n") });
      continue;
    }
    const h = l.match(/^\s*(#{1,6})\s+(.*?)\s*#*\s*$/);
    if (h) { out.push({ k: "h", level: h[1].length, c: parseInline(h[2]) }); i++; continue; }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { out.push({ k: "hr" }); i++; continue; }
    if (/^\s*>/.test(l)) {
      const q: string[] = [];
      while (i < lines.length && /^\s*>/.test(lines[i])) q.push(lines[i++].replace(/^\s*>\s?/, ""));
      out.push({ k: "quote", c: parseLines(q) });
      continue;
    }
    if (l.includes("|") && i + 1 < lines.length && isTableSep(lines[i + 1])) {
      const head = cells(l).map(parseInline);
      const align = cells(lines[i + 1]).map((c) => (c.startsWith(":") && c.endsWith(":") ? "c" : c.endsWith(":") ? "r" : "l") as "l" | "r" | "c");
      i += 2;
      const rows: Inline[][][] = [];
      while (i < lines.length && lines[i].includes("|") && lines[i].trim()) rows.push(cells(lines[i++]).map(parseInline));
      out.push({ k: "table", head, align, rows });
      continue;
    }
    const li = l.match(listRe);
    if (li) {
      const base = indentOf(l);
      const ordered = /\d/.test(li[2]);
      const items: ListItem[] = [];
      while (i < lines.length) {
        const cur = lines[i];
        const m = cur.match(listRe);
        if (m && indentOf(cur) === base && /\d/.test(m[2]) === ordered) {
          const text = [m[3]];
          const sub: string[] = [];
          i++;
          // The item's continuation lines and nested list, until a sibling or a dedent.
          while (i < lines.length) {
            const n = lines[i];
            if (!n.trim()) {
              if (i + 1 < lines.length && indentOf(lines[i + 1]) > base && lines[i + 1].trim()) { sub.push(""); i++; continue; }
              break;
            }
            if (indentOf(n) <= base) break;
            if (!sub.length && !listRe.test(n) && !/^\s*(```|\|)/.test(n)) text.push(n.trim());
            else sub.push(n);
            i++;
          }
          const minIndent = Math.min(...sub.filter((x) => x.trim()).map(indentOf));
          items.push({ c: parseInline(text.join(" ")), sub: sub.length ? parseLines(sub.map((x) => x.slice(Math.min(minIndent, indentOf(x))))) : [] });
          continue;
        }
        const next = i + 1 < lines.length ? lines[i + 1].match(listRe) : null;
        if (!cur.trim() && next && indentOf(lines[i + 1]) === base && /\d/.test(next[2]) === ordered) { i++; continue; }
        break;
      }
      out.push({ k: ordered ? "ol" : "ul", items });
      continue;
    }
    const para: string[] = [];
    while (i < lines.length && lines[i].trim() && !/^\s*(#{1,6}\s|```|~~~|>)/.test(lines[i]) && !listRe.test(lines[i]) && !(lines[i].includes("|") && i + 1 < lines.length && isTableSep(lines[i + 1]))) para.push(lines[i++].trim());
    if (!para.length) { para.push(l.trim()); i++; }
    out.push({ k: "p", c: parseInline(para.join(" ")) });
  }
  return out;
}

export type MdDocProps = {
  text: string;
  /** Resolves an image path to a URL that may be shown (a data URL), or null to show the alt text. */
  image: (src: string) => string | null;
  /** Called with a link's address when it is clicked. */
  onLink: (href: string) => void;
};

function Spans(props: { c: Inline[]; doc: MdDocProps }): JSX.Element {
  return (
    <For each={props.c}>{(n) => (
      <Switch fallback={(n as { t: string }).t}>
        <Match when={n.k === "b"}><b><Spans c={(n as { c: Inline[] }).c} doc={props.doc} /></b></Match>
        <Match when={n.k === "i"}><i><Spans c={(n as { c: Inline[] }).c} doc={props.doc} /></i></Match>
        <Match when={n.k === "code"}><code>{(n as { t: string }).t}</code></Match>
        <Match when={n.k === "link"}>
          <button class="linkish" data-tip={(n as { href: string }).href} onClick={() => props.doc.onLink((n as { href: string }).href)}>
            <Spans c={(n as { c: Inline[] }).c} doc={props.doc} />
          </button>
        </Match>
        <Match when={n.k === "img"}>
          {(() => {
            const im = n as { alt: string; src: string };
            const url = props.doc.image(im.src);
            return url ? <img class="md-img" src={url} alt={im.alt} title={im.alt} /> : <span class="dim">[chart: {im.alt}]</span>;
          })()}
        </Match>
      </Switch>
    )}</For>
  );
}

function Blocks(props: { b: Block[]; doc: MdDocProps }): JSX.Element {
  return (
    <For each={props.b}>{(b) => {
      switch (b.k) {
        case "h": {
          const c = <Spans c={b.c} doc={props.doc} />;
          return b.level <= 1 ? <h2>{c}</h2> : b.level === 2 ? <h3>{c}</h3> : <h4>{c}</h4>;
        }
        case "p": return <p><Spans c={b.c} doc={props.doc} /></p>;
        case "ul":
        case "ol": {
          const items = <For each={b.items}>{(it) => <li><Spans c={it.c} doc={props.doc} /><Show when={it.sub.length}><Blocks b={it.sub} doc={props.doc} /></Show></li>}</For>;
          return b.k === "ul" ? <ul>{items}</ul> : <ol>{items}</ol>;
        }
        case "table": return (
          <div class="md-table">
            <table class="grid">
              <thead><tr><For each={b.head}>{(h, j) => <th class={b.align[j()] === "r" ? "r" : b.align[j()] === "c" ? "c" : ""}><Spans c={h} doc={props.doc} /></th>}</For></tr></thead>
              <tbody><For each={b.rows}>{(r) => <tr><For each={r}>{(c, j) => <td class={b.align[j()] === "r" ? "r" : ""}><Spans c={c} doc={props.doc} /></td>}</For></tr>}</For></tbody>
            </table>
          </div>
        );
        case "code": return <pre class="md-code"><code>{b.t}</code></pre>;
        case "quote": return <blockquote><Blocks b={b.c} doc={props.doc} /></blockquote>;
        case "hr": return <hr />;
      }
    }}</For>
  );
}

export function MdDoc(props: MdDocProps) {
  const blocks = () => parseMd(props.text);
  return <div class="md-doc"><Blocks b={blocks()} doc={props} /></div>;
}

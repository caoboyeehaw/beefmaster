// Small Rust tokenizer for the read-only code viewer. Not a parser: it colors comments,
// strings, chars, numbers, keywords, types, macros, attributes and lifetimes, which is all a
// reader needs. Output is split into lines so the viewer can number and highlight them.

export type TokKind = "com" | "str" | "num" | "kw" | "ty" | "mac" | "attr" | "life" | "fn" | "txt";
export interface Tok { k: TokKind; t: string }

const KW = new Set(
  ("as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub " +
    "ref return self Self static struct super trait true type unsafe use where while").split(" "),
);
const PRIM = new Set("bool char f32 f64 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize str".split(" "));

// Order matters: comments and strings before anything that could match inside them.
const RE = new RegExp(
  [
    String.raw`(?<com>//[^\n]*|/\*[\s\S]*?\*/)`,
    String.raw`(?<raw>r(?<h>#*)"[\s\S]*?"\k<h>)`,
    String.raw`(?<str>b?"(?:\\[\s\S]|[^"\\])*")`,
    String.raw`(?<chr>b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^'\\\n])')`,
    String.raw`(?<life>'[a-zA-Z_][a-zA-Z0-9_]*)`,
    String.raw`(?<attr>#!?\[[^\]\n]*\])`,
    String.raw`(?<num>\b\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?(?:_?(?:f32|f64|[iu](?:8|16|32|64|128|size)))?\b)`,
    String.raw`(?<mac>\b[a-zA-Z_][a-zA-Z0-9_]*!)`,
    String.raw`(?<id>\b[a-zA-Z_][a-zA-Z0-9_]*\b)`,
  ].join("|"),
  "g",
);

/** Tokenize a whole file (block comments and raw strings can span lines). */
export function tokenize(src: string): Tok[] {
  const out: Tok[] = [];
  let last = 0;
  let prevWord = "";
  const push = (k: TokKind, t: string) => {
    if (!t) return;
    const top = out[out.length - 1];
    if (top && top.k === k && k === "txt") top.t += t;
    else out.push({ k, t });
  };
  for (const m of src.matchAll(RE)) {
    const i = m.index ?? 0;
    push("txt", src.slice(last, i));
    const g = m.groups ?? {};
    const t = m[0];
    if (g.com) push("com", t);
    else if (g.raw || g.str || g.chr) push("str", t);
    else if (g.life) push("life", t);
    else if (g.attr) push("attr", t);
    else if (g.num) push("num", t);
    else if (g.mac) push("mac", t);
    else if (g.id) {
      const k: TokKind = KW.has(t) ? "kw" : PRIM.has(t) || /^[A-Z]/.test(t) ? "ty" : prevWord === "fn" ? "fn" : "txt";
      push(k, t);
      prevWord = t;
      last = i + t.length;
      continue;
    }
    if (!/^\s*$/.test(t)) prevWord = "";
    last = i + t.length;
  }
  push("txt", src.slice(last));
  return out;
}

/** Split tokens into lines, cutting tokens that contain newlines. */
export function toLines(toks: Tok[]): Tok[][] {
  const lines: Tok[][] = [[]];
  for (const tok of toks) {
    const parts = tok.t.split("\n");
    parts.forEach((p, j) => {
      if (j > 0) lines.push([]);
      if (p) lines[lines.length - 1].push({ k: tok.k, t: p });
    });
  }
  return lines;
}

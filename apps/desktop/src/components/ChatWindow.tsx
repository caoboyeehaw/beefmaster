// A small Claude-style chat window with one agent (opened from the Hive or an agent card) or
// with the helper (floating, bottom right). Nothing said here places an order (bm-agents chat).
import type { JSX } from "solid-js";
import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { compact } from "../lib/fmt";
import type { ChatThread } from "../lib/types";
import { AgentSprite } from "./AgentSprite";
import { Md } from "./PostBody";
import { MicButton } from "./MicButton";

export interface ChatWindowProps {
  agent: string;
  onClose: () => void;
  /** Fixed over the whole app (the helper) instead of inside its pane. */
  floating?: boolean;
  /** Extra arguments sent with each message (the helper's UI snapshot). */
  extra?: () => Record<string, unknown>;
  /** Called with the reply text after each answer. */
  onReply?: (text: string) => void;
  /** Display transform for replies (strips the helper's action tags). */
  clean?: (text: string) => string;
  /** Shown while the thread is empty. */
  intro?: JSX.Element;
  /** Note pinned above the messages, e.g. an order from the Hive. */
  banner?: string;
  /** Replaces the portrait (the helper's own sprite). */
  avatar?: (size: number) => JSX.Element;
}

export function ChatWindow(props: ChatWindowProps) {
  const [thread, setThread] = createSignal<ChatThread | null>(null);
  const [draft, setDraft] = createSignal("");
  const [pending, setPending] = createSignal<string | null>(null);
  const [error, setError] = createSignal("");
  let list!: HTMLDivElement;
  let input!: HTMLTextAreaElement;

  const load = (id: string) => {
    setThread(null);
    setError("");
    call<ChatThread>("agent_chat", { agent: id }).then(setThread, (e) => setError(String(e)));
  };
  createEffect(on(() => props.agent, load));
  // The helper's visits write into agent chats behind the scenes: reload when one lands.
  onMount(() => {
    const onVisit = (e: Event) => { if ((e as CustomEvent<string>).detail === props.agent && !pending()) load(props.agent); };
    window.addEventListener("bm-chat-updated", onVisit);
    onCleanup(() => window.removeEventListener("bm-chat-updated", onVisit));
  });
  const scroll = () => queueMicrotask(() => { if (list) list.scrollTop = list.scrollHeight; });
  createEffect(on([thread, pending], scroll));

  const send = async () => {
    const text = draft().trim();
    if (!text || pending()) return;
    setPending(text);
    setDraft("");
    setError("");
    try {
      const t = await call<ChatThread>("agent_chat_send", { agent: props.agent, message: text, ...props.extra?.() });
      setThread(t);
      const last = t.messages[t.messages.length - 1];
      if (last?.role === "agent") props.onReply?.(last.text);
    } catch (e) {
      setError(String(e));
      setDraft(text);
    }
    setPending(null);
    input?.focus();
  };
  const clear = async () => {
    try { setThread(await call<ChatThread>("agent_chat_clear", { agent: props.agent })); } catch (e) { setError(String(e)); }
  };
  onMount(() => {
    input?.focus();
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const name = () => thread()?.name ?? props.agent;
  const win = () => (
    <div class="chatwin" classList={{ float: !!props.floating }} role="dialog" aria-label={`Chat with ${name()}`} data-testid="chat-window">
      <div class="chatwin-h">
        {props.avatar ? props.avatar(32) : <AgentSprite id={props.agent} size={32} />}
        <div class="who">
          <b>{name()}</b>
          <span class="dim">{thread()?.role ?? ""}{thread() ? ` · ${thread()!.model}${thread()!.effort ? ` ${thread()!.effort}` : ""}` : ""}{thread()?.can_edit ? " · can edit code" : ""}</span>
        </div>
        <div class="grow" />
        <Show when={thread()}>
          {(t) => (
            <div class="chat-ctx" data-tip="Context used by this chat session; past the cap a fresh session starts with the last few messages">
              <span class="dim">{compact(t().context_tokens)} / {compact(t().context_cap)}</span>
              <div class="meter"><i style={{ width: `${Math.min(100, (t().context_tokens / t().context_cap) * 100)}%` }} /></div>
            </div>
          )}
        </Show>
        <button class="icon-btn" data-tip="Start a new conversation" onClick={() => void clear()} data-testid="chat-clear">
          <svg viewBox="0 0 14 14"><path d="M2 4h10M5 4V2h4v2M3.5 4l.7 8h5.6l.7-8" /></svg>
        </button>
        <button class="icon-btn" data-tip="Close (Esc)" onClick={() => props.onClose()} data-testid="chat-close">
          <svg viewBox="0 0 14 14"><path d="M3 3l8 8M11 3l-8 8" /></svg>
        </button>
      </div>
      <Show when={props.banner}><div class="chat-banner" data-testid="chat-banner">{props.banner}</div></Show>
      <div class="chatwin-body" ref={list} data-testid="chat-messages">
        <Show when={thread() && !thread()!.messages.length && !pending()}>
          <div class="chat-empty">
            {props.avatar ? props.avatar(64) : <AgentSprite id={props.agent} size={64} />}
            {props.intro ?? (
              <>
                <p>Ask {name()} about the market, its strategy or its paper account.</p>
                <p class="dim">Text only: nothing said here places an order.</p>
              </>
            )}
          </div>
        </Show>
        <For each={thread()?.messages ?? []}>
          {(m) => (
            <div class="msg" classList={{ me: m.role === "user", visitor: m.role === "helper" }}>
              <Show when={m.role === "helper"}><span class="msg-from" data-testid="chat-helper-line">Claude · helper visit</span></Show>
              <Show when={m.role !== "agent"} fallback={<div class="bubble"><Md text={props.clean ? props.clean(m.text) : m.text} /></div>}>
                <div class="bubble">{m.text}</div>
              </Show>
            </div>
          )}
        </For>
        <Show when={pending()}>
          <div class="msg me"><div class="bubble">{pending()}</div></div>
          <div class="msg"><div class="bubble typing" data-testid="chat-typing">{name()} is thinking<span class="dots"><i>.</i><i>.</i><i>.</i></span></div></div>
        </Show>
      </div>
      <Show when={error()}><div class="err chat-err">{error()}</div></Show>
      <div class="chatwin-in">
        <textarea
          ref={input}
          rows={2}
          placeholder={props.banner ? `Tell ${name()} what to do…` : `Message ${name()}…`}
          value={draft()}
          onInput={(e) => setDraft(e.currentTarget.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(); } }}
          data-testid="chat-input"
        />
        <MicButton for={() => input} testid="chat-mic" />
        <button class="btn primary" disabled={!draft().trim() || !!pending()} onClick={() => void send()} data-testid="chat-send" data-tip="Send (Enter). Shift+Enter for a new line.">
          Send
        </button>
      </div>
    </div>
  );
  return props.floating ? win() : (
    <div class="chat-modal-bg" data-testid="chat-modal" onMouseDown={(e) => e.target === e.currentTarget && props.onClose()}>
      {win()}
    </div>
  );
}

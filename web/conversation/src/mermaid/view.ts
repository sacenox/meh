import { el, grows, iconButton } from "../dom.ts";
import { type Folds, type Send, copyButton, registerOpener } from "../markdown-view.ts";
import { type MermaidErrorKind, type MermaidRenderResult, type MermaidRenderer, svgToDataUrl } from "./renderer.ts";
import type { MermaidSurface } from "./signature.ts";

export interface DiagramPreview {
  svg: string;
  width: number;
  height: number;
  title: string;
  source: string;
  surface: MermaidSurface;
}

export type OpenDiagram = (diagram: DiagramPreview, from: HTMLElement) => void;

export interface MermaidContext {
  renderer: MermaidRenderer;
  openDiagram?: OpenDiagram;
}

export interface MermaidBlockOptions {
  title?: string;
  folds?: Folds;
  context: MermaidContext;
  isWhole?: boolean;
  inCard?: boolean;
  surface?: MermaidSurface;
}

type StoredState = {
  text: string;
  title?: string;
};

const FOLD_CODE_LINES = 35;
const MIN_SCALE = 0.65;
const MAX_INLINE_HEIGHT = 480;
const MAX_CARD_HEIGHT = 220;
const states = new WeakMap<Element, StoredState>();

const lineCountOf = (text: string) => {
  if (!text) return 0;
  let count = 1;
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) count++;
  return count;
};

function errorLabelOf(kind: MermaidErrorKind): string {
  switch (kind) {
    case "syntax":
      return "Syntax error";
    case "timeout":
      return "Took too long to draw";
    case "too_large":
      return "Too large to draw";
    case "unavailable":
    case "render":
      return "Couldn't draw diagram";
  }
}

function buildTitle(title: string | undefined, inCard: boolean): HTMLElement {
  if (inCard) return el("span", { class: "code-title" });
  if (title) {
    return el(
      "span",
      { class: "code-title" },
      el("span", { class: "code-lang" }, "mermaid"),
      el("span", { class: "code-sep" }, "·"),
      el("span", { class: "code-file", title }, title),
    );
  }
  return el("span", { class: "code-title" }, el("span", { class: "code-lang" }, "mermaid"));
}

export function mermaidBlock(text: string, send: Send, options: MermaidBlockOptions): HTMLElement {
  const { folds, context, isWhole = false, inCard = false, surface = "deep" } = options;
  let currentText = text;
  let currentTitle = options.title;
  let mode: "diagram" | "code" = "diagram";
  let userPickedMode = false;
  let rendered: Extract<MermaidRenderResult, { svg: string }> | null = null;
  let errorState: { kind: MermaidErrorKind; detail: string } | null = null;
  let requestSeq = 0;

  const titleNode = buildTitle(currentTitle, inCard);
  const errorSep = el("span", { class: "code-sep mermaid-err-sep", hidden: true }, "·");
  const errorBadge = el("span", { class: "mermaid-err", hidden: true });
  if (!inCard) titleNode.append(errorSep);
  titleNode.append(errorBadge);

  const diagramTab = el(
    "button",
    {
      class: "code-wrap",
      onclick: () => {
        if (!rendered) return;
        userPickedMode = true;
        mode = "diagram";
        syncView();
      },
    },
    "Diagram",
  );
  const codeTab = el(
    "button",
    {
      class: "code-wrap",
      onclick: () => {
        userPickedMode = true;
        mode = "code";
        syncView();
      },
    },
    "Code",
  );
  const modeGroup = el("span", { class: "mermaid-tabs" }, diagramTab, codeTab);
  modeGroup.setAttribute("role", "group");
  modeGroup.setAttribute("aria-label", "Diagram view");

  const openLightbox = (from: HTMLElement) => {
    if (!rendered || !context.openDiagram) return;
    context.openDiagram(
      {
        svg: rendered.svg,
        width: rendered.width,
        height: rendered.height,
        title: currentTitle || "Diagram",
        source: currentText,
        surface,
      },
      from,
    );
  };

  const expand = iconButton("expand", "Expand diagram", () => openLightbox(expand));
  expand.classList.add("mermaid-expand");
  expand.hidden = true;

  const copy = inCard ? null : copyButton(() => send({ call: "copy", text: currentText }), "Copy");
  const head = el("div", { class: "code-head" }, titleNode, el("span", { class: "code-acts" }, modeGroup, expand, copy));

  const img = el("img", { class: "mermaid-img" });
  img.alt = currentTitle ? `Mermaid diagram: ${currentTitle}` : "Mermaid diagram";
  img.draggable = false;
  const canvas = el(
    "button",
    {
      class: "mermaid-canvas",
      title: "Expand diagram",
      label: currentTitle ? `Expand ${currentTitle}` : "Expand diagram",
      onclick: () => openLightbox(canvas),
    },
    img,
  );
  const stage = el("div", { class: "mermaid-stage", hidden: true }, canvas);

  const codeEl = el("code", {}, currentText);
  const pre = el("pre", { class: "code" }, codeEl);
  pre.tabIndex = 0;
  const scroll = el("div", { class: "code-scroll" }, pre);
  const foldKey = folds ? `code ${folds.key}` : "";
  const foldButton = el("button", { class: "code-fold", hidden: true });
  const syncFold = () => {
    const showingCode = !scroll.hidden;
    const lines = lineCountOf(currentText);
    const canFold = showingCode && !!folds && lines > FOLD_CODE_LINES;
    const isFolded = canFold && !folds!.opened.has(foldKey);
    scroll.classList.toggle("is-folded", isFolded);
    foldButton.hidden = !canFold;
    if (canFold) {
      foldButton.textContent = isFolded ? `Show all ${lines} lines` : "Show less";
      foldButton.setAttribute("aria-expanded", String(!isFolded));
    }
  };
  const toggleFold = () => {
    if (!folds) return;
    if (!folds.opened.delete(foldKey)) folds.opened.add(foldKey);
    syncFold();
  };
  registerOpener(scroll, toggleFold);
  foldButton.onclick = () => {
    if (!folds) return;
    folds.keep(foldButton, toggleFold);
  };

  const classes = ["codebox", "has-head", "is-mermaid"];
  if (isWhole) classes.push("is-whole");
  if (inCard) classes.push("in-card");
  const box = el("div", { class: classes.join(" ") }, head, stage, scroll, foldButton);
  states.set(box, { text: currentText, title: currentTitle });

  const applyDiagram = (next: Extract<MermaidRenderResult, { svg: string }>) => {
    rendered = next;
    errorState = null;
    img.src = svgToDataUrl(next.svg);
    img.width = next.width;
    img.height = next.height;
    const maxHeight = isWhole ? Infinity : inCard ? MAX_CARD_HEIGHT : MAX_INLINE_HEIGHT;
    const heightScale = next.height > maxHeight ? maxHeight / next.height : 1;
    const capWidth = Math.max(1, Math.round(next.width * heightScale));
    const minReadable = Math.min(capWidth, Math.max(1, Math.round(capWidth * MIN_SCALE)));
    canvas.style.setProperty("--mermaid-w", `${capWidth}px`);
    canvas.style.setProperty("--mermaid-min", `${minReadable}px`);
    if (!userPickedMode) mode = "diagram";
    syncView();
  };

  const applyError = (kind: MermaidErrorKind, detail: string) => {
    rendered = null;
    errorState = { kind, detail };
    mode = "code";
    syncView();
  };

  const syncView = () => {
    const hasDiagram = rendered !== null;
    const showDiagram = hasDiagram && mode === "diagram";
    stage.hidden = !showDiagram;
    scroll.hidden = showDiagram;
    diagramTab.disabled = !hasDiagram;
    diagramTab.setAttribute("aria-pressed", String(showDiagram));
    codeTab.setAttribute("aria-pressed", String(!showDiagram));
    expand.hidden = !showDiagram || !context.openDiagram;
    const hasError = errorState !== null;
    errorSep.hidden = !hasError || inCard;
    errorBadge.hidden = !hasError;
    errorBadge.textContent = errorState ? errorLabelOf(errorState.kind) : "";
    errorBadge.title = errorState?.detail ?? "";
    head.classList.toggle("has-error", hasError);
    syncFold();
  };

  const requestRender = (background: boolean) => {
    const seq = ++requestSeq;
    const source = currentText;
    const cached = context.renderer.peek(source, surface);
    if (cached) {
      if ("svg" in cached) applyDiagram(cached);
      else applyError(cached.errorKind, cached.error);
      return;
    }
    if (!background) {
      rendered = null;
      errorState = null;
      syncView();
    }
    void context.renderer.render(source, surface).then((result) => {
      if (seq !== requestSeq || source !== currentText) return;
      if ("svg" in result) applyDiagram(result);
      else applyError(result.errorKind, result.error);
    });
  };

  syncView();
  const cachedNow = context.renderer.peek(currentText, surface);
  if (cachedNow) {
    if ("svg" in cachedNow) applyDiagram(cachedNow);
    else applyError(cachedNow.errorKind, cachedNow.error);
  }
  queueMicrotask(() => {
    if (!box.isConnected) return;
    context.renderer.watch(box, () => requestRender(true));
    if (!cachedNow) requestRender(false);
  });

  return grows(box, (next) => {
    const incoming = states.get(next);
    if (!incoming) return;
    states.set(box, incoming);
    const titleChanged = incoming.title !== currentTitle;
    const textChanged = incoming.text !== currentText;
    if (titleChanged) {
      currentTitle = incoming.title;
      const rebuilt = buildTitle(currentTitle, inCard);
      if (!inCard) rebuilt.append(errorSep);
      rebuilt.append(errorBadge);
      head.firstElementChild?.replaceWith(rebuilt);
      img.alt = currentTitle ? `Mermaid diagram: ${currentTitle}` : "Mermaid diagram";
      canvas.setAttribute("aria-label", currentTitle ? `Expand ${currentTitle}` : "Expand diagram");
    }
    if (textChanged) {
      currentText = incoming.text;
      codeEl.textContent = currentText;
      requestRender(false);
    }
  });
}

import mermaid, { MermaidError } from "mermaid";
import type { Look } from "../proto.ts";
import { type MermaidSurface, svgWithSize, themeVariablesOf } from "./theme.ts";

type RenderRequest = {
  type: "mermaid-render";
  id: number;
  source: string;
  look: Look;
  surface?: MermaidSurface;
};

let renderSeq = 0;
let queue: Promise<void> = Promise.resolve();

function errorSummary(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error ?? "Syntax error");
  const lines = raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  const summary = lines.slice(0, 2).join(" — ") || "Syntax error";
  return summary.length > 240 ? `${summary.slice(0, 237)}...` : summary;
}

function errorKindOf(error: unknown): "syntax" | "render" {
  if (error instanceof MermaidError) return "syntax";
  const name = error instanceof Error ? error.name : "";
  if (/syntax|parse|mermaid/i.test(name)) return "syntax";
  const message = error instanceof Error ? error.message : String(error ?? "");
  if (/parse|syntax|unknown diagram|no diagram type|expected /i.test(message)) return "syntax";
  return "render";
}

function normalizeSvg(svg: string, width: number, height: number): { svg: string; width: number; height: number } {
  const sized = svgWithSize(svg, width, height);
  try {
    const doc = new DOMParser().parseFromString(sized.svg, "image/svg+xml");
    const root = doc.documentElement;
    if (root && root.localName.toLowerCase() === "svg" && !doc.querySelector("parsererror")) {
      root.setAttribute("width", String(sized.width));
      root.setAttribute("height", String(sized.height));
      return { svg: new XMLSerializer().serializeToString(root), width: sized.width, height: sized.height };
    }
  } catch {
    return sized;
  }
  return sized;
}

async function handleRender({ id, source, look, surface }: RenderRequest) {
  try {
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      suppressErrorRendering: true,
      theme: "base",
      output: { cssVariables: false },
      themeVariables: themeVariablesOf(look, surface ?? "deep"),
    });
    const result = await mermaid.render(`meh-mermaid-${++renderSeq}`, source);
    const sized = normalizeSvg(result.svg, result.width, result.height);
    parent.postMessage({ type: "mermaid-result", id, svg: sized.svg, width: sized.width, height: sized.height }, "*");
  } catch (error) {
    parent.postMessage({ type: "mermaid-result", id, errorKind: errorKindOf(error), error: errorSummary(error) }, "*");
  } finally {
    document.body?.replaceChildren();
  }
}

addEventListener("message", ({ source, data }) => {
  if (source !== parent || typeof data !== "object" || data === null) return;
  const message = data as Partial<RenderRequest>;
  if (message.type === "mermaid-render" && typeof message.id === "number" && typeof message.source === "string" && message.look) {
    queue = queue.then(() => handleRender(message as RenderRequest));
  }
});

parent.postMessage({ type: "mermaid-ready" }, "*");

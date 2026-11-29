import type { Heading, Parent, Root, RootContent } from "mdast";
import { slugs } from "./slug";

/** Marks the links the renderer turns into router links and code chips. */
export const WIKI_SCHEME = "wikilink:";
export const CODE_SCHEME = "codelink:";

function collectHeadings(node: Root | Parent, out: Heading[]): void {
  for (const child of node.children) {
    if (child.type === "heading") out.push(child);
    if ("children" in child) collectHeadings(child as Parent, out);
  }
}

/** The heading as written in the source, without its `#` marks: what the engine slugs. */
function rawTitle(source: string, heading: Heading): string {
  const start = heading.position?.start.offset;
  const end = heading.position?.end.offset;
  if (start === undefined || end === undefined) return "";
  const firstLine = source.slice(start, end).split("\n")[0] ?? "";
  return firstLine
    .replace(/^\s{0,3}#{1,6}[ \t]*/, "")
    .replace(/[ \t]+#+[ \t]*$/, "")
    .trim();
}

/** A remark plugin that gives every heading the engine's anchor as its `id`. */
export function headingIds(source: string) {
  return () => (tree: Root) => {
    const found: Heading[] = [];
    collectHeadings(tree, found);
    const anchors = slugs(found.map((heading) => rawTitle(source, heading)));
    found.forEach((heading, i) => {
      heading.data = { ...heading.data, hProperties: { id: anchors[i] } };
    });
  };
}

const WIKILINK = /\[\[([^\]]+)\]\]/g;

function splitText(value: string): RootContent[] {
  const out: RootContent[] = [];
  let last = 0;
  for (const match of value.matchAll(WIKILINK)) {
    const target = (match[1] ?? "").trim();
    if (target === "") continue;
    if (match.index > last) out.push({ type: "text", value: value.slice(last, match.index) });
    const isCode = target.startsWith("code:");
    out.push({
      type: "link",
      url: `${isCode ? CODE_SCHEME : WIKI_SCHEME}${encodeURIComponent(isCode ? target.slice("code:".length) : target)}`,
      children: [{ type: "text", value: isCode ? target.slice("code:".length) : target }],
    });
    last = match.index + match[0].length;
  }
  if (last === 0) return [{ type: "text", value }];
  if (last < value.length) out.push({ type: "text", value: value.slice(last) });
  return out;
}

function rewrite(parent: Parent): void {
  const next: RootContent[] = [];
  for (const child of parent.children) {
    if (child.type === "text") {
      next.push(...splitText(child.value));
      continue;
    }
    // Inline code and fences are not text nodes, so `[[x]]` inside them is left alone, as the engine does.
    if (child.type !== "link" && "children" in child) rewrite(child as Parent);
    next.push(child);
  }
  parent.children = next;
}

/** `<!-- ^k3f9 CS-12 -->`: the anchor comment that gives a paragraph its links. */
const PARA_ANCHOR = /^<!--\s*(\^[a-z0-9]{1,12})(?:\s[\s\S]*)?-->$/;

function anchorOf(node: RootContent): string | null {
  return node.type === "html" ? (PARA_ANCHOR.exec(node.value.trim())?.[1] ?? null) : null;
}

function markParagraphs(parent: Parent): void {
  const kept: RootContent[] = [];
  for (const child of parent.children) {
    // A comment on a line of its own is a block of its own: it is dropped, nothing else.
    if (anchorOf(child) !== null) continue;
    if (child.type === "paragraph") {
      const anchor = child.children.map(anchorOf).find((found) => found !== null) ?? null;
      if (anchor !== null) {
        child.children = child.children.filter((inline) => anchorOf(inline) === null);
        const last = child.children.at(-1);
        if (last?.type === "text") last.value = last.value.trimEnd();
        // A tight list drops the paragraph element, so the item carries the anchor instead.
        const holder = parent.type === "listItem" && parent.children[0] === child ? parent : child;
        holder.data = { ...holder.data, hProperties: { ...holder.data?.hProperties, id: anchor } };
      }
    }
    if ("children" in child) markParagraphs(child as Parent);
    kept.push(child);
  }
  parent.children = kept;
}

/**
 * A remark plugin for the paragraph anchors stone writes: the comment is dropped and its paragraph
 * (or list item) gets the anchor as its `id`, so `#^k3f9` reaches it and the renderer can show
 * its links.
 */
export function paragraphAnchors() {
  return (tree: Root) => markParagraphs(tree);
}

/** A remark plugin that turns `[[target]]` into links and `[[code:name]]` into code links. */
export function wikilinks() {
  return (tree: Root) => rewrite(tree);
}

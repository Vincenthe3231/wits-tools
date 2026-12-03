import { HighlightStyle } from "@codemirror/language";
import { styleTags, Tag, tags } from "@lezer/highlight";

// Distinguish inline spans from fenced code, which also uses the monospace tag.
const inlineCode = Tag.define(tags.monospace);
export const inlineCodeHighlighting = styleTags({ "InlineCode/...": inlineCode });

// Adapt WitsFlow's semantic highlighting to the WITS Tools theme.
export const sourceHighlighting = HighlightStyle.define([
  { tag: [tags.meta, tags.punctuation, tags.comment], color: "var(--text-primary)" },
  { tag: tags.heading, color: "var(--accent-strong)", fontWeight: "700" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: inlineCode, backgroundColor: "var(--surface-toolbar)", borderRadius: "0.2em" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--accent-strong)", textDecoration: "underline" },
  {
    tag: [tags.keyword, tags.operator, tags.typeName],
    color: "var(--accent-strong)",
    fontWeight: "600",
  },
  { tag: [tags.string, tags.regexp, tags.number, tags.bool], color: "var(--accent-strong)" },
  { tag: tags.invalid, textDecoration: "underline wavy" },
]);

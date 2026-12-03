/** Configures the Visual Markdown schema and checks whether files can be edited safely. */
import { Editor, type JSONContent, type NodeConfig, type NodeViewRenderer } from "@tiptap/core";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import { Markdown } from "@tiptap/markdown";
import { Marked } from "marked";

import { VisualImage } from "./visual-image";
import { HeadingSections } from "./heading-sections";
import { CodeContinuation, starterKitWithCodeBlocks } from "../editor/code-block-extension";
import { ParagraphIndent } from "../editor/paragraph-indent";

const lexer = new Marked({ gfm: true });
const isEmptyParagraph = (block: JSONContent) => block.type === "paragraph" && !block.content?.length;

const sourceOnly = new Map([
  ["html", "raw HTML"],
  ["table", "tables"],
  ["del", "strikethrough"],
]);

// Give empty blocks explicit Markdown so inserting one is safe before the user types.
function visualStarterKit(codeBlockView?: NodeViewRenderer, isReadOnly?: () => boolean) {
  return starterKitWithCodeBlocks(codeBlockView, isReadOnly).extend({
    addExtensions() {
      return (this.parent?.() ?? []).map((extension) => {
        if (extension.name === "doc") {
          return extension.extend({
            renderMarkdown(node, helpers) {
              const blocks = node.content ?? [];
              const first = blocks.findIndex((block) => !isEmptyParagraph(block));
              if (first < 0) return "";
              let end = blocks.length;
              while (end > first && isEmptyParagraph(blocks[end - 1])) end--;
              const afterFence = blocks[end - 1]?.type === "codeBlock";
              const body = helpers.renderChildren(blocks.slice(first, afterFence ? end : undefined), "\n\n");
              return "\n".repeat(first) + body + (afterFence ? "\n".repeat(blocks.length - end) : "");
            },
          });
        }
        if (extension.name === "paragraph") {
          return extension.extend({
            addAttributes() {
              return { codeContinuation: { default: false, rendered: false } };
            },
            // The default paragraph parser unwraps lone images for block image schemas.
            parseMarkdown(token, helpers) {
              const tokens = token.tokens ?? [];
              if (tokens.length === 1 && tokens[0].type === "image") {
                return helpers.createNode("paragraph", undefined, helpers.parseInline(tokens));
              }
              return this.parent?.(token, helpers) ?? [];
            },
            renderMarkdown(node, helpers, context) {
              // The document renderer's paragraph separators already preserve top-level blank lines.
              return !node.content?.length && context.parentType === "doc"
                ? ""
                : (this.parent?.(node, helpers, context) ?? "");
            },
          } satisfies Partial<NodeConfig>);
        }
        if (extension.name === "heading") {
          return extension.extend({
            renderMarkdown(node, helpers, context) {
              return node.content?.length
                ? (this.parent?.(node, helpers, context) ?? "")
                : "#".repeat(Number(node.attrs?.level ?? 1));
            },
          });
        }
        if (extension.name === "code") {
          // Markdown allows inline code inside emphasis, strong text, and links.
          return extension.extend({ excludes: "" });
        }
        if (extension.name === "horizontalRule") {
          return extension.extend({
            // An edited document may begin with a divider. Use a marker that cannot open YAML.
            renderMarkdown: () => "***",
          });
        }
        if (extension.name === "blockquote") {
          return extension.extend({
            renderMarkdown(node, helpers, context) {
              const empty =
                node.content?.length === 1 &&
                !node.content[0].content?.length &&
                node.content[0].type === "paragraph";
              return empty ? "> &nbsp;" : (this.parent?.(node, helpers, context) ?? "");
            },
          });
        }
        if (extension.name === "listItem") {
          return extension.extend({
            renderMarkdown(node, helpers, context) {
              const output = this.parent?.(node, helpers, context) ?? "";
              if (node.content?.length !== 1 || node.content[0].content?.length) {
                return output;
              }
              return context.parentType === "orderedList" ? output + "&nbsp;" : output + " ";
            },
          });
        }
        return extension;
      });
    },
  });
}

// An unused continuation is a blank editing line, so omit it from the saved Markdown.
export function serializeVisualMarkdown(editor: Editor) {
  const doc = editor.state.doc;
  const content: JSONContent = doc.toJSON();
  if (doc.childCount > 1 && doc.lastChild?.type.name === "paragraph" && !doc.lastChild.childCount &&
      doc.lastChild.attrs.codeContinuation &&
      doc.child(doc.childCount - 2).type.name === "codeBlock") {
    content.content?.pop();
  }
  return editor.markdown?.serialize(content);
}

// The task tokenizer requires whitespace after an otherwise empty checkbox marker.
const VisualTaskItem = TaskItem.extend({
  renderMarkdown(node, helpers, context) {
    const output = this.parent?.(node, helpers, context) ?? "";
    return node.content?.length === 1 && !node.content[0].content?.length ? output + " " : output;
  },
});

// Share the same extensions for editing, compatibility checks, and round trips.
export function markdownExtensions(codeBlockView?: NodeViewRenderer, isReadOnly?: () => boolean) {
  return [
    visualStarterKit(codeBlockView, isReadOnly).configure({
      strike: false,
      underline: false,
      trailingNode: false,
      link: { openOnClick: false, autolink: false, linkOnPaste: false },
    }),
    TaskList,
    // The live task NodeView needs the same selector as the serialized HTML.
    VisualTaskItem.configure({ nested: true, HTMLAttributes: { "data-type": "taskItem" } }),
    VisualImage,
    Markdown,
    HeadingSections,
    CodeContinuation,
    ParagraphIndent,
  ];
}

// Keep the compatibility reason available for both the toast and the persistent mode hint.
export type VisualIssue = {
  code: "visualUnsupportedContent" | "visualRoundTripFailed";
  reason: string;
};

type VisualContent = { content: JSONContent } | VisualIssue;

// Leading newlines each occupy a Source row. Tiptap's default parser counts pairs.
export function parseVisualMarkdown(manager: NonNullable<Editor["markdown"]>, source: string): JSONContent {
  const leading = /^(?:[ \t]*\r?\n)+/.exec(source)?.[0];
  if (leading?.length === source.length) return manager.parse(source);
  const content = manager.parse(source.slice(leading?.length ?? 0));
  let blocks = content.content ?? [];
  let end = blocks.length;
  while (end > 0 && isEmptyParagraph(blocks[end - 1])) end--;
  if (blocks[end - 1]?.type === "codeBlock") {
    const tokens = lexer.lexer(source);
    const last = tokens[tokens.length - 1];
    const code = last?.type === "space" ? tokens[tokens.length - 2] : last;
    if (code?.type === "code") {
      const raw = code.raw + (last.type === "space" ? last.raw : "");
      const opening = /^ {0,3}(`{3,}|~{3,})[^\n]*\n/.exec(raw)?.[1];
      const closing = /\n {0,3}(`{3,}|~{3,})[ \t]*((?:\r?\n[ \t]*)*)$/.exec(raw);
      if (opening && closing && closing[1][0] === opening[0] && closing[1].length >= opening.length) {
        const rows = closing[2].match(/\n/g)?.length ?? 0;
        blocks = [...blocks.slice(0, end), ...Array.from({ length: rows }, () => ({ type: "paragraph" }))];
      }
    }
  }
  const rows = leading?.match(/\n/g)?.length ?? 0;
  return {
    ...content,
    content: [...Array.from({ length: rows }, () => ({ type: "paragraph" })), ...blocks],
  };
}

// A leading dash rule is Markdown unless a closing fence surrounds YAML-like metadata.
function hasFrontMatter(source: string) {
  if (/^\+\+\+[ \t]*\r?\n/.test(source)) return true;
  const opening = /^---[ \t]*\r?\n/.exec(source);
  if (!opening) return false;
  const body = source.slice(opening[0].length);
  const closing = /^(?:---|\.\.\.)[ \t]*(?=\r?\n|$)/m.exec(body);
  if (!closing) return false;
  const firstEntry = body.slice(0, closing.index).split(/\r?\n/).map((line) => line.trim())
    .find((line) => line && !line.startsWith("#"));
  return firstEntry !== undefined && /^(?:[{[%]|(?:-\s+)?[^:]+:(?:\s|$))/.test(firstEntry);
}

export function checkedVisualContent(editor: Editor, markdown: string): VisualContent {
  const source = markdown.replace(/^\uFEFF/, "");
  if (hasFrontMatter(source)) {
    return { code: "visualUnsupportedContent", reason: "This document contains front matter. Edit it in Source mode." };
  }

  try {
    let unsupported: string | undefined;
    const sourceTokens = lexer.lexer(source);
    lexer.walkTokens(sourceTokens, (token) => {
      unsupported ??= sourceOnly.get(token.type);
    });
    if (unsupported) {
      return { code: "visualUnsupportedContent", reason: `This document contains ${unsupported}. Edit it in Source mode.` };
    }

    const manager = editor.markdown;
    if (!manager) {
      return { code: "visualRoundTripFailed", reason: "The Visual editor could not load." };
    }

    const content = parseVisualMarkdown(manager, source);
    const doc = editor.schema.nodeFromJSON(content);
    if (doc.childCount > 0) {
      doc.check();
    }

    const serialized = manager.serialize(content);
    // Compare independently rendered Markdown, including link targets and task states.
    // These HTML strings are only compared, never inserted into the page.
    // Older versions used a standalone entity for an empty top-level paragraph.
    const comparableSource = sourceTokens.filter((token) =>
      token.type !== "paragraph" || !/^(?:&nbsp;|\u00a0)$/.test(token.text));
    if (lexer.parser(comparableSource) === lexer.parse(serialized)) {
      return { content };
    }
  } catch {
    return { code: "visualRoundTripFailed", reason: "This Markdown could not be converted safely. Edit it in Source mode." };
  }

  return {
    code: "visualRoundTripFailed",
    reason:
      "Visual mode would change this document’s content or structure. Edit it in Source mode.",
  };
}

export function formatVisualMarkdown(markdown: string, original: string): string {
  const text = original.includes("\r\n") ? markdown.replace(/\r?\n/g, "\r\n") : markdown;
  return original.startsWith("\uFEFF") ? "\uFEFF" + text : text;
}

// Find real Markdown images, including reference-style links, while ignoring examples in code fences.
export function markdownImageSources(markdown: string): string[] {
  const sources = new Set<string>();

  lexer.walkTokens(lexer.lexer(markdown.replace(/^\uFEFF/, "")), (token) => {
    if (token.type === "image" && typeof token.href === "string") {
      sources.add(token.href);
    }
  });

  return [...sources];
}

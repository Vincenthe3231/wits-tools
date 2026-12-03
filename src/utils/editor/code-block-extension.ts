/** Shares the Tiptap code block schema, Markdown fences, and keyboard behavior. */
import {
  Extension, Node as TiptapNode, textblockTypeInputRule, type NodeConfig, type NodeViewRenderer,
} from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { Plugin, TextSelection } from "@tiptap/pm/state";

import { codeFenceAttributes, codeFenceInfo, fencedCode } from "../markdown-editor/code-fences";
import { codeBlockHighlighting } from "./code-block-highlighting";

// Extend the installed StarterKit node so older documents keep the same node type.
function extendCodeBlock(codeBlock: TiptapNode, codeBlockView?: NodeViewRenderer, isReadOnly?: () => boolean) {
  return codeBlock.extend({
    addOptions() {
      return { ...this.parent?.(), isReadOnly };
    },
    addAttributes() {
      return { ...this.parent?.(), title: { default: "", rendered: false } };
    },
    addNodeView() {
      return codeBlockView ?? null;
    },
    addProseMirrorPlugins() {
      const plugins = this.parent?.() ?? [];
      return codeBlockView ? [...plugins, codeBlockHighlighting()] : plugins;
    },
    // Marked has already recognized code, including indented and nested fences.
    parseMarkdown(token, helpers) {
      // Read the raw info string because the Markdown lexer unescapes quotes in it.
      const opening = /^ {0,3}(?:`{3,}|~{3,})([^\r\n]*)/.exec(token.raw ?? "");
      return helpers.createNode(
        "codeBlock",
        codeFenceAttributes(opening?.[1].trim() ?? token.lang ?? ""),
        token.text ? [helpers.createTextNode(token.text)] : [],
      );
    },
    // Preserve literal code and both fences, even if the body contains a fence of its own.
    renderMarkdown(node) {
      const text = node.content?.map((child) => child.text ?? "").join("") ?? "";
      const info = codeFenceInfo(node.attrs?.language ?? "", node.attrs?.title ?? "");
      return fencedCode(text, info);
    },
    addInputRules() {
      // Accept dotted and mixed-case language tags as well as ordinary identifiers.
      return [/^```([^\s`]+)?[\t \n]$/, /^~~~([^\s~]+)?[\t \n]$/].map((find) =>
        textblockTypeInputRule({
          find,
          type: this.type,
          getAttributes: (match) => ({ language: match[1] ?? null }),
        }));
    },
    addKeyboardShortcuts() {
      const inherited = this.parent?.();
      const indent = (remove: boolean) => this.editor.commands.command(({ tr, dispatch }) => {
        const { selection } = tr;
        const { $from, $to } = selection;
        if (!(selection instanceof TextSelection) || $from.parent !== $to.parent ||
            $from.parent.type !== this.type) return false;
        if (!dispatch) return true;
        if (!remove && selection.empty) {
          tr.insertText("  ");
          return true;
        }
        const text = $from.parent.textContent;
        const start = text.slice(0, $from.parentOffset).lastIndexOf("\n") + 1;
        const end = $to.parentOffset;
        const blockStart = $from.start();
        const stepsBefore = tr.steps.length;
        let offset = start;
        for (const line of text.slice(start).split("\n")) {
          if (offset >= end && offset !== start) break;
          const position = tr.mapping.map(blockStart + offset);
          const prefix = /^(?: {1,2}|\t)/.exec(line)?.[0];
          if (!remove) tr.insertText("  ", position);
          else if (prefix) tr.delete(position, position + prefix.length);
          offset += line.length + 1;
        }
        return tr.steps.length > stepsBefore;
      });
      return {
        ...inherited,
        Tab: () => indent(false),
        "Shift-Tab": () => indent(true),
        Enter: (context) => {
          const { editor } = context;
          const { empty, $from } = editor.state.selection;
          if (empty && $from.parent.type === this.type && $from.parentOffset === $from.parent.content.size) {
            const closing = /(?:^|\n)(?:`{3,}|~{3,})[ \t]*$/.exec($from.parent.textContent);
            if (closing) {
              // A closing fence typed on its own line hands the caret to the following paragraph.
              return editor.commands.command(({ tr }) => {
                tr.delete($from.start() + closing.index, $from.pos);
                const after = tr.mapping.map($from.after());
                const paragraph = editor.schema.nodes.paragraph;
                if (tr.doc.resolve(after).nodeAfter?.type !== paragraph) {
                  tr.insert(after, paragraph.create({ codeContinuation: after === tr.doc.content.size }));
                }
                tr.setSelection(TextSelection.create(tr.doc, after + 1)).scrollIntoView();
                return true;
              });
            }
          }
          return inherited?.Enter?.(context) ?? false;
        },
      };
    },
  } satisfies Partial<NodeConfig>);
}

// Apply the same code block extension alongside each editor’s existing StarterKit options.
export function starterKitWithCodeBlocks(codeBlockView?: NodeViewRenderer, isReadOnly?: () => boolean) {
  return StarterKit.extend({
    addExtensions() {
      return (this.parent?.() ?? []).map((extension) => extension.name === "codeBlock"
        ? extendCodeBlock(extension as TiptapNode, codeBlockView, isReadOnly)
        : extension);
    },
  });
}

// A document ending in a code block needs a place to continue writing in the canvas.
export const CodeContinuation = Extension.create({
  name: "codeContinuation",
  addProseMirrorPlugins() {
    return [new Plugin({
      appendTransaction(transactions, _previous, state) {
        if (state.doc.lastChild?.type.name === "codeBlock" && transactions.some((transaction) => transaction.docChanged)) {
          return state.tr.insert(state.doc.content.size, state.schema.nodes.paragraph.create({ codeContinuation: true }));
        }
      },
    })];
  },
});

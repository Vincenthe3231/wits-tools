import type { LanguageDescription } from "@codemirror/language";
import { highlightTree, tagHighlighter, tags } from "@lezer/highlight";
import type { Node } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

import { sourceCodeLanguage } from "../../const/markdown-editor/code-languages";

const highlighter = tagHighlighter([
  { tag: [tags.keyword, tags.modifier, tags.controlKeyword, tags.operatorKeyword], class: "code-token-keyword" },
  { tag: [tags.typeName, tags.className, tags.namespace], class: "code-token-type" },
  { tag: [tags.variableName, tags.propertyName, tags.attributeName, tags.tagName, tags.labelName], class: "code-token-name" },
  { tag: [tags.string, tags.regexp, tags.escape], class: "code-token-string" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], class: "code-token-literal" },
  { tag: [tags.operator, tags.separator, tags.meta], class: "code-token-operator" },
  { tag: tags.comment, class: "code-token-comment" },
]);

type Token = { from: number; to: number; className: string };

// A quoted value can span lines and contain a literal #. Unquoted # starts a comment.
function dotenvTokens(text: string): Token[] {
  const records = /^([^\S\r\n]*)(?:(export)([^\S\r\n]+))?(?:([\w.-]+)([^\S\r\n]*)(=)([^\S\r\n]*)("(?:\\[\s\S]|[^"\\])*"|(?:'[^']*'|`[^`]*`)|[^#\r\n]*?)([^\S\r\n]*))?(#[^\r\n]*)?(?=\r?$)/gm;
  const tokens: Token[] = [];
  for (const match of text.matchAll(records)) {
    const [, indent, keyword, afterKeyword, key, beforeEquals, equals, afterEquals, value, afterValue, comment] = match;
    let from = match.index! + indent.length;
    const add = (part: string | undefined, className: string) => {
      if (!part) return;
      tokens.push({ from, to: from + part.length, className });
      from += part.length;
    };
    add(keyword, "code-token-keyword");
    from += afterKeyword?.length ?? 0;
    add(key, "code-token-name");
    from += beforeEquals?.length ?? 0;
    add(equals, "code-token-operator");
    from += afterEquals?.length ?? 0;
    const literal = value && /^(?:[+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:e[+-]?\d+)?|true|false|null)$/i.test(value);
    add(value, literal ? "code-token-literal" : "code-token-string");
    from += afterValue?.length ?? 0;
    add(comment, "code-token-comment");
  }
  return tokens;
}

const key = new PluginKey<{ decorations: DecorationSet; pending: Set<LanguageDescription> }>("codeBlockHighlighting");

export function codeBlockHighlighting() {
  const tokenCache = new WeakMap<Node, Token[]>();
  const requested = new Set<LanguageDescription>();

  function build(doc: Node) {
    const pending = new Set<LanguageDescription>();
    const decorations: Decoration[] = [];
    doc.descendants((node, pos) => {
      if (node.type.name !== "codeBlock") return;
      let tokens = tokenCache.get(node);
      if (!tokens) {
        const language = String(node.attrs.language ?? "").split(/\s+/, 1)[0].toLowerCase();
        const isDotenv = /^\.?(?:env|dotenv)$/.test(language);
        const grammar = language && !isDotenv ? sourceCodeLanguage(language) : null;
        if (grammar && !grammar.support) {
          pending.add(grammar);
          return false;
        }
        const text = node.textContent;
        const parsedTokens = isDotenv ? dotenvTokens(text) : [];
        if (grammar?.support && text) {
          highlightTree(grammar.support.language.parser.parse(text), highlighter, (from, to, className) => {
            parsedTokens.push({ from, to, className });
          });
        }
        tokens = parsedTokens;
        tokenCache.set(node, tokens);
      }
      for (const { from, to, className } of tokens) {
        decorations.push(Decoration.inline(pos + 1 + from, pos + 1 + to, { class: className }));
      }
      return false;
    });
    return { decorations: DecorationSet.create(doc, decorations), pending };
  }

  return new Plugin({
    key,
    state: {
      init: (_config, state) => build(state.doc),
      apply: (transaction, previous) => transaction.docChanged || transaction.getMeta(key)
        ? build(transaction.doc)
        : previous,
    },
    props: {
      decorations: (state) => key.getState(state)?.decorations,
    },
    view(view) {
      function loadLanguages() {
        for (const grammar of key.getState(view.state)?.pending ?? []) {
          if (requested.has(grammar)) continue;
          requested.add(grammar);
          void grammar.load().then(() => {
            if (!view.isDestroyed && key.getState(view.state)?.pending.has(grammar)) {
              view.dispatch(view.state.tr.setMeta(key, true).setMeta("addToHistory", false));
            }
          }, () => {
            // Keep the original text readable if the grammar is unavailable.
          });
        }
      }
      loadLanguages();
      return { update: loadLanguages };
    },
  });
}

import { expect, test } from "bun:test";
import { getSchema } from "@tiptap/core";
import { EditorState } from "@tiptap/pm/state";

import { codeLanguageOptions, sourceCodeLanguage } from "../src/const/markdown-editor/code-languages";
import { codeBlockHighlighting } from "../src/utils/editor/code-block-highlighting";
import { visualExtensions } from "../src/utils/visual-editor/visual-document";

const schema = getSchema(visualExtensions());

function editorState(language: string, code: string) {
  const plugin = codeBlockHighlighting();
  const block = schema.nodes.codeBlock.create({ language }, schema.text(code));
  const state = EditorState.create({ doc: schema.nodes.doc.create(null, block), plugins: [plugin] });
  const tokens = (current: EditorState) => plugin.getState(current)!.decorations.find().map((decoration) => [
    current.doc.textBetween(decoration.from, decoration.to),
    (decoration.type as unknown as { attrs: { class: string } }).attrs.class,
  ]);
  return { state, tokens };
}

test("colors dotenv keys, spaced assignments, and quoted hashes without changing the code", () => {
  const code = '# settings\nexport PORT = 3000 # local\nNAME="a#b\nnext"\n';
  const { state, tokens } = editorState(".env", code);
  expect(tokens(state)).toEqual([
    ["# settings", "code-token-comment"],
    ["export", "code-token-keyword"],
    ["PORT", "code-token-name"],
    ["=", "code-token-operator"],
    ["3000", "code-token-literal"],
    ["# local", "code-token-comment"],
    ["NAME", "code-token-name"],
    ["=", "code-token-operator"],
    ['"a#b\nnext"', "code-token-string"],
  ]);
  expect(state.doc.textContent).toBe(code);
});

test("uses the current grammar and clears highlighting on a switch to plain text", async () => {
  await sourceCodeLanguage("ts")!.load();
  const code = 'const title: string = "Hello";';
  const { state, tokens } = editorState("ts", code);
  expect(tokens(state)).toContainEqual(["const", "code-token-keyword"]);
  expect(tokens(state)).toContainEqual(["string", "code-token-type"]);
  expect(tokens(state)).toContainEqual(['"Hello"', "code-token-string"]);

  const plain = state.apply(state.tr.setNodeAttribute(0, "language", "plaintext"));
  expect(tokens(plain)).toEqual([]);
  expect(plain.doc.textContent).toBe(code);
  const unknown = plain.apply(plain.tr.setNodeAttribute(0, "language", "custom-fence"));
  expect(tokens(unknown)).toEqual([]);
});

test("each picker language has a grammar or an explicit plain text or dotenv handler", () => {
  const unresolved = codeLanguageOptions
    .filter(({ value }) => value !== "plaintext" && value !== ".env" && !sourceCodeLanguage(value))
    .map(({ label }) => label);
  expect(unresolved).toEqual([]);
});

/** Shares fence language choices with the Source editor's syntax parser. */
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";

// Multiword catalog labels still need a one-word Markdown fence tag.
const fenceTag = (name: string) => name.toLowerCase().replace(/\s+/g, "-");

// Resolve dotted file extensions and dotenv fences without changing their saved tags.
export function sourceCodeLanguage(info: string) {
  const normalized = info.toLowerCase().replace(/^\./, "");
  const name = normalized === "env" || normalized === "dotenv" ? "shell" : normalized;
  return LanguageDescription.matchLanguageName(languages, name, false)
    ?? languages.find((language) => language.extensions.includes(name) || fenceTag(language.name) === name)
    ?? null;
}

// Offer every installed language with a single-word tag, plus two common unhighlighted formats.
const choices = new Map([
  ["plaintext", { label: "Plain text", search: "plaintext plain text txt text" }],
  [".env", { label: ".env (dotenv)", search: ".env dotenv env environment" }],
]);
for (const language of languages) {
  const value = language.extensions.find((extension) => sourceCodeLanguage(extension) === language)
    ?? language.alias.find((alias) => !/\s/.test(alias) && sourceCodeLanguage(alias) === language)
    ?? fenceTag(language.name);
  if (value && !choices.has(value)) {
    const search = [language.name, ...language.alias, ...language.extensions].join(" ").toLowerCase();
    choices.set(value, { label: language.name, search });
  }
}
export const codeLanguageOptions = Array.from(choices, ([value, choice]) => ({ value, ...choice }));

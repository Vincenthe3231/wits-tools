/** Builds matching Markdown fences for Source insertion and Formatted serialization. */

// Recognize an opening fence on its own line, including a dotted language tag.
export const openingCodeFence = /^(`{3,}|~{3,})([^\s`~]+)?[ \t]*$/;

// Keep captions in optional fence metadata so the code body remains portable.
export function codeFenceAttributes(info: string) {
  const caption = /\stitle=("(?:\\.|[^"\\])*")$/.exec(info);
  if (caption) {
    try {
      return { language: info.slice(0, caption.index).trimEnd() || null, title: JSON.parse(caption[1]) as string };
    } catch {
      // Leave malformed or foreign metadata intact.
    }
  }
  return { language: info || null, title: "" };
}

export function codeFenceInfo(language: string, title: string) {
  return title ? (language || "plaintext") + " title=" + JSON.stringify(title) : language;
}

// A longer fence keeps embedded Markdown examples inside the code block.
export function fencedCode(text: string, info = "") {
  const language = info.split(/[\r\n]/, 1)[0];
  const marker = language.includes("`") ? "~" : "`";
  const runs = text.match(marker === "`" ? /`+/g : /~+/g) ?? [];
  const width = runs.reduce((longest, run) => Math.max(longest, run.length + 1), 3);
  const fence = marker.repeat(width);
  return fence + language + "\n" + text + "\n" + fence;
}

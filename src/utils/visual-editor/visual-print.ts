/** Opens the browser print dialog with a clean, vector-preserving document snapshot. */
import { copyBoardArtwork } from "./board-png";

const printStyle = `
@media screen { .visual-print-snapshot { display: none; } }
@media print {
  @page { size: auto; margin: 15mm; }
  body > :not(.visual-print-snapshot) { display: none !important; }
  html, body { overflow: visible !important; height: auto !important; color-scheme: light; }
  body { margin: 0; background: #fff; }
  .visual-print-snapshot { color: #24312b; background: #fff; font: 11pt/1.55 "Segoe UI", sans-serif; overflow-wrap: anywhere; }
  h1, h2, h3, h4, h5, h6 { break-after: avoid; line-height: 1.25; }
  p, pre, ul, ol, table, blockquote, figure { margin-block: 0 0.8em; }
  pre { font: 9pt "Cascadia Mono", monospace; white-space: pre-wrap; }
  blockquote { margin-inline: 0; padding-inline-start: 1em; border-inline-start: 2px solid #94af9d; }
  img { max-width: 100%; height: auto; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 0.25em 0.45em; border: 1px solid #94af9d; text-align: start; vertical-align: top; }
  tr { break-inside: avoid; }
  a { color: #24483d; }
  [data-type="taskList"] { list-style: none; padding-inline-start: 0; }
  [data-type="taskItem"] { display: flex; gap: 0.4em; }
  .editor-section-child {
    --inset: calc(var(--editor-section-depth) * 0.8em);
    margin-inline-start: var(--inset);
    max-inline-size: calc(100% - var(--inset));
  }
  figure { break-inside: avoid; text-align: center; print-color-adjust: exact; }
  figure svg { display: block; width: 100%; height: auto; max-height: 230mm; }
}
`;

// Keep images and inline SVGs in the PDF. Printing always includes folded document sections.
export async function printVisualDocument(editor: HTMLElement, name: string) {
  await document.fonts?.ready;
  const body = editor.cloneNode(true) as HTMLElement;
  const previews = [...body.querySelectorAll(".board-preview")];
  editor.querySelectorAll(".board-preview").forEach((preview, index) => {
    const artwork = preview.querySelector<SVGSVGElement>(".board-preview-art");
    if (!artwork) {
      previews[index].remove();
      return;
    }
    const figure = document.createElement("figure");
    const copy = copyBoardArtwork(artwork);
    // The original SVG stays mounted, so give its print markers distinct document IDs.
    copy.querySelectorAll("marker[id]").forEach((marker) => {
      const original = marker.id;
      marker.id = `print-${index}-${original}`;
      copy.querySelectorAll("[marker-end]").forEach((path) => {
        if (path.getAttribute("marker-end") === `url(#${original})`) path.setAttribute("marker-end", `url(#${marker.id})`);
      });
    });
    copy.style.background = getComputedStyle(artwork).getPropertyValue("--surface-editor").trim();
    figure.className = previews[index].className.replace(/\bboard-preview(?:-blank)?\b/g, "");
    figure.style.cssText = (previews[index] as HTMLElement).style.cssText;
    figure.append(copy);
    previews[index].replaceWith(figure);
  });

  // Print the code and optional caption even when the editor's code panel is collapsed.
  body.querySelectorAll<HTMLElement>(".markdown-code-block").forEach((block) => {
    const caption = block.querySelector<HTMLInputElement>(".code-block-name")?.value.trim();
    const code = document.createElement("pre");
    code.textContent = block.querySelector("pre")?.textContent ?? "";
    const section = document.createElement("section");
    section.className = block.className;
    section.classList.remove("markdown-code-block");
    section.style.cssText = block.style.cssText;
    if (caption) {
      const label = document.createElement("p");
      label.textContent = caption;
      section.append(label);
    }
    section.append(code);
    block.replaceWith(section);
  });
  body.querySelectorAll(".editor-heading-toggle, .ProseMirror-gapcursor, .ProseMirror-trailingBreak").forEach((element) => element.remove());
  body.removeAttribute("contenteditable");

  // Mount a print-only snapshot beside the app, compatible with the desktop frame policy.
  body.className = "visual-print-snapshot";
  const style = document.createElement("style");
  style.textContent = printStyle;
  document.head.append(style);
  document.body.append(body);
  const savedTitle = document.title;
  const clean = () => {
    window.removeEventListener("afterprint", clean);
    document.title = savedTitle;
    body.remove();
    style.remove();
  };
  try {
    await Promise.all([...body.querySelectorAll("img")].map((image) => image.decode().catch(() => undefined)));
    document.title = name;
    window.addEventListener("afterprint", clean, { once: true });
    window.print();
  } catch (error) {
    clean();
    throw error;
  }
}

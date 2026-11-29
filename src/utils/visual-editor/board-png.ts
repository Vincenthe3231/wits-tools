/** Rasterizes the shared Board artwork at a chosen export size. */
import { boardViewBox, type Frame } from "./board";

const MAX_EDGE = 8192;
const MAX_PIXELS = 32_000_000;

export type BoardPngSize = { label: string; width: number; height: number };

// Offer high pixel density while keeping the drawing inside practical bitmap limits.
export function boardPngSizes(bounds: Frame): BoardPngSize[] {
  const maximum = Math.min(MAX_EDGE / bounds.width, MAX_EDGE / bounds.height,
    Math.sqrt(MAX_PIXELS / (bounds.width * bounds.height)));
  const scaleFor = (scale: number) => Math.min(scale, maximum);
  const options = [
    { label: "Standard", scale: scaleFor(1) },
    { label: "High resolution", scale: scaleFor(4) },
  ];
  if (options[0].scale === options[1].scale) options.shift();
  return options.map(({ label, scale }) => ({
    label, width: Math.max(1, Math.floor(bounds.width * scale)), height: Math.max(1, Math.floor(bounds.height * scale)),
  }));
}

const artworkStyle = [
  "fill", "stroke", "stroke-width", "stroke-linejoin", "stroke-linecap", "stroke-dasharray",
  "font-family", "font-size", "font-weight", "text-anchor", "paint-order",
];

// Standalone SVGs and print snapshots need the artwork's resolved theme values.
export function copyBoardArtwork(svg: SVGSVGElement) {
  const copy = svg.cloneNode(true) as SVGSVGElement;
  const source = [svg, ...svg.querySelectorAll<SVGElement>("*")];
  const target = [copy, ...copy.querySelectorAll<SVGElement>("*")];
  for (const [index, element] of source.entries()) {
    const style = getComputedStyle(element);
    for (const property of artworkStyle) {
      const value = style.getPropertyValue(property);
      if (value) target[index].style.setProperty(property, value);
    }
  }
  copy.querySelectorAll(".board-link-hit").forEach((element) => element.remove());
  return copy;
}

export async function renderBoardPng(svg: SVGSVGElement, bounds: Frame, size: BoardPngSize) {
  await document.fonts?.ready;
  const copy = copyBoardArtwork(svg);
  copy.setAttribute("viewBox", boardViewBox(bounds));
  copy.setAttribute("width", String(size.width));
  copy.setAttribute("height", String(size.height));
  const svgUrl = URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(copy)], { type: "image/svg+xml" }));
  try {
    const image = new Image();
    image.src = svgUrl;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Canvas encoding is unavailable.");
    context.fillStyle = getComputedStyle(svg).getPropertyValue("--surface-editor").trim();
    context.fillRect(0, 0, size.width, size.height);
    context.drawImage(image, 0, 0);
    return await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((blob) => blob ? resolve(blob) : reject(new Error("PNG encoding failed.")), "image/png");
    });
  } finally {
    URL.revokeObjectURL(svgUrl);
  }
}

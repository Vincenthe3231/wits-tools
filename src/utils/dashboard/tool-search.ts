/** Filters the live tool catalog for the sidebar and dashboard. */
import { tools } from "../../const/dashboard/tools";

// Accept one missing, extra, substituted, or transposed letter in longer terms.
function matchesTypo(term: string, word: string) {
  if (term.length < 3 || Math.abs(term.length - word.length) > 1) return false;
  let index = 0;
  while (index < term.length && term[index] === word[index]) index++;
  const a = term.slice(index);
  const b = word.slice(index);
  if (term.length !== word.length) return a.length > b.length ? a.slice(1) === b : b.slice(1) === a;
  return a.slice(1) === b.slice(1) ||
    (a[0] === b[1] && a[1] === b[0] && a.slice(2) === b.slice(2));
}

export function searchTools(query: string) {
  const terms = query.toLowerCase().trim().split(/\s+/).filter(Boolean);

  return tools.flatMap((tool) => {
    const name = tool.name.toLowerCase();
    const text = `${name} ${tool.description} ${tool.keywords}`.toLowerCase();
    const words = text.match(/[\p{L}\p{N}]+/gu) ?? [];
    let score = 0;
    for (const term of terms) {
      if (name.includes(term)) score += 3;
      else if (text.includes(term)) score += 2;
      else if (words.some((word) => matchesTypo(term, word))) score++;
      else return [];
    }
    return [{ tool, score }];
  }).sort((a, b) => b.score - a.score).map(({ tool }) => tool);
}

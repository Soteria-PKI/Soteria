// Fuzzy search of list toolbars (SS-261, plan 007 S15).
// Rule: case and accents do not count. Each query word must match, in any
// order, in any field: as part of text, or, for a word of 4 or more letters
// without digits, as start of a text word with 1 typo (2 from 8 letters).
// A typo is one letter added, removed, changed or two letters swapped.
// A hyphen counts as a space ("brake-pads" = "brake pads").

export type SearchField = string | number | null | undefined;

/** Lower case, without accents ("Écrou" -> "ecrou"). */
export function normalize(text: string): string {
  return text.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/** Edits from a to b: add, remove, change, or swap of two letters side by side. */
export function editDistance(a: string, b: string): number {
  const rows: number[][] = [];
  for (let i = 0; i <= a.length; i++) {
    rows.push([i]);
    for (let j = 1; j <= b.length; j++) {
      if (i === 0) {
        rows[i].push(j);
        continue;
      }
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let best = Math.min(
        rows[i - 1][j] + 1,
        rows[i][j - 1] + 1,
        rows[i - 1][j - 1] + cost,
      );
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        best = Math.min(best, rows[i - 2][j - 2] + 1);
      }
      rows[i].push(best);
    }
  }
  return rows[a.length][b.length];
}

// Text words end at white space or punctuation only, so ß, ø and
// non-Latin letters stay inside a word.
const WORD_BREAK = /[\s!"#$%&'()*+,./:;<=>?@[\\\]^_`{|}~«»‘’“”…–—]+/;

/** Normalized text with a space for each hyphen. */
function searchText(text: string): string {
  return normalize(text).replace(/-/g, " ");
}

function allowedTypos(word: string): number {
  if (word.length < 4 || /[0-9]/.test(word)) return 0;
  return word.length >= 8 ? 2 : 1;
}

/** True when start of textWord is near word. */
function nearStart(word: string, textWord: string, typos: number): boolean {
  for (let n = word.length - typos; n <= word.length + typos; n++) {
    if (n < 1 || n > textWord.length) continue;
    if (editDistance(word, textWord.slice(0, n)) <= typos) return true;
  }
  return false;
}

function wordMatches(word: string, text: string, textWords: string[]): boolean {
  if (text.includes(word)) return true;
  const typos = allowedTypos(word);
  return typos > 0 && textWords.some((w) => nearStart(word, w, typos));
}

/** True when every word of query matches one of fields. Empty query matches. */
export function fuzzyMatch(query: string, fields: SearchField[]): boolean {
  const words = searchText(query).split(/\s+/).filter((w) => w !== "");
  if (words.length === 0) return true;
  const text = searchText(
    fields
      .filter((f) => f !== null && f !== undefined)
      .map((f) => String(f))
      .join(" "),
  );
  const textWords = text.split(WORD_BREAK).filter((w) => w !== "");
  return words.every((word) => wordMatches(word, text, textWords));
}

/** Items that match query, in their order. */
export function fuzzyFilter<T>(
  items: T[],
  query: string,
  fields: (item: T) => SearchField[],
): T[] {
  return items.filter((item) => fuzzyMatch(query, fields(item)));
}

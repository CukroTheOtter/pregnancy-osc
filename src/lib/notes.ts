// Release notes (a tag's message) as blocks for the What's new pop-up.

export type NoteBlock = { kind: "title" | "text"; text: string } | { kind: "list"; items: string[] };

/** Lines starting with "- " or "* " become a list; a short first line above a list is its title. */
export function noteBlocks(notes: string): NoteBlock[] {
  const out: NoteBlock[] = [];
  for (const raw of notes.replace(/\r/g, "").split("\n")) {
    const line = raw.trim();
    if (!line) continue;
    const item = /^[-*•]\s+(.*)$/.exec(line);
    const last = out.at(-1);
    if (item) {
      if (last?.kind === "list") last.items.push(item[1]);
      else out.push({ kind: "list", items: [item[1]] });
    } else out.push({ kind: "text", text: line });
  }
  const [first, second] = out;
  if (first?.kind === "text" && second?.kind === "list") out[0] = { kind: "title", text: first.text };
  return out;
}

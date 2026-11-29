import { describe, expect, it } from "vitest";
import { noteBlocks } from "./notes";

describe("release notes", () => {
  it("turns a title and dashes into a titled list", () => {
    expect(noteBlocks("Sessions and more\r\n\r\n    - One\n    - Two\n")).toEqual([
      { kind: "title", text: "Sessions and more" },
      { kind: "list", items: ["One", "Two"] },
    ]);
  });

  it("keeps plain notes as text", () => {
    expect(noteBlocks("Fix: the belly stays hidden.")).toEqual([{ kind: "text", text: "Fix: the belly stays hidden." }]);
    expect(noteBlocks("")).toEqual([]);
  });
});

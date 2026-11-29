import { describe, expect, it } from "vitest";
import { noteBlocks, whatsNewDue } from "./notes";

describe("what's new after a start", () => {
  it("shows after an update, once", () => {
    expect(whatsNewDue("0.18.0", "0.19.0", true)).toBe("show");
    expect(whatsNewDue("0.19.0", "0.19.0", true)).toBe("none");
  });

  it("shows for people who used the app before it had this", () => {
    expect(whatsNewDue(null, "0.19.0", true)).toBe("show");
  });

  it("stays quiet on a new install", () => {
    expect(whatsNewDue(null, "0.19.0", false)).toBe("quiet");
  });
});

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

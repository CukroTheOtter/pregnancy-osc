import { describe, expect, it } from "vitest";
import { noteBlocks, noteParts, whatsNewDue } from "./notes";

describe("links in the notes", () => {
  it("turns the project's links into links, named by their last part", () => {
    expect(noteParts("Added Feel it. Setup: https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/feel-it.md.")).toEqual([
      { text: "Added Feel it. Setup: " },
      { text: "feel-it.md", url: "https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/feel-it.md" },
      { text: "." },
    ]);
  });

  it("leaves other sites and plain text alone", () => {
    expect(noteParts("See https://example.com/x for more")).toEqual([{ text: "See https://example.com/x for more" }]);
    expect(noteParts("No links here")).toEqual([{ text: "No links here" }]);
  });
});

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

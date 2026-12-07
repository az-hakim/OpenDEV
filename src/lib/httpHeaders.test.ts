import { describe, expect, it } from "vitest";
import { parseHeaderLines } from "@/lib/httpHeaders";

describe("parseHeaderLines", () => {
  it("parses one header per line", () => {
    expect(parseHeaderLines("Accept: application/json\nX-Token: abc")).toEqual([
      { name: "Accept", value: "application/json" },
      { name: "X-Token", value: "abc" },
    ]);
  });

  it("keeps colons inside values and skips malformed lines", () => {
    expect(
      parseHeaderLines("X-Origin: http://127.0.0.1:3000\nnot a header\n\n : empty\n")
    ).toEqual([{ name: "X-Origin", value: "http://127.0.0.1:3000" }]);
  });

  it("returns no headers for empty input", () => {
    expect(parseHeaderLines("")).toEqual([]);
  });
});

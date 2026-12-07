import type { HttpHeader } from "@/bindings";

/**
 * Parse textarea content of `Name: value` lines into request headers.
 * Blank lines and lines without a colon are skipped; the first colon is the separator.
 */
export function parseHeaderLines(raw: string): HttpHeader[] {
  return raw
    .split("\n")
    .map((line) => {
      const separator = line.indexOf(":");
      if (separator === -1) return null;
      const name = line.slice(0, separator).trim();
      return name ? { name, value: line.slice(separator + 1).trim() } : null;
    })
    .filter((header): header is HttpHeader => header !== null);
}

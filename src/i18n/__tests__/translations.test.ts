import { describe, expect, it } from "vitest";
import { translations } from "../translations";

describe("Agent Voice i18n parity", () => {
  it("keeps English and Turkish keys strictly synchronized", () => {
    const flatten = (obj: Record<string, unknown>, prefix = ""): string[] =>
      Object.entries(obj)
        .flatMap(([k, v]) => {
          const p = prefix ? `${prefix}.${k}` : k;
          return v && typeof v === "object"
            ? flatten(v as Record<string, unknown>, p)
            : [p];
        })
        .sort();

    expect(flatten(translations.en as unknown as Record<string, unknown>)).toEqual(
      flatten(translations.tr as unknown as Record<string, unknown>),
    );
  });
});

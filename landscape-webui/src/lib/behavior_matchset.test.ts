import { describe, expect, it } from "vitest";
import {
  canonicalMatchset,
  isMatchSetAny,
  normalizeMatchSet,
} from "./behavior_matchset";

describe("canonical matchset (frontend side)", () => {
  it("matches the shared Rust fixture byte for byte", () => {
    expect(
      canonicalMatchset({
        custom: ["b", "a", "a"],
        object: ["y", "x"],
      }),
    ).toBe('{"custom":["a","b"],"object":["x","y"]}');
  });

  it("is order independent for custom and object", () => {
    expect(normalizeMatchSet({ custom: ["b", "a"], object: ["x"] })).toEqual({
      custom: ["a", "b"],
      object: ["x"],
    });
  });

  it("treats an empty matchset as any", () => {
    expect(isMatchSetAny({})).toBe(true);
    expect(isMatchSetAny({ custom: [], object: [] })).toBe(true);
    expect(isMatchSetAny({ custom: ["a"] })).toBe(false);
  });
});

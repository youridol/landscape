import type { MatchSet } from "@landscape-router/types/api/schemas";

export function matchset_custom_to_text(matchSet?: MatchSet): string {
  return (matchSet?.custom ?? []).join("\n");
}

export function matchset_object_to_text(matchSet?: MatchSet): string {
  return (matchSet?.object ?? []).join("\n");
}

export function text_to_matchset(
  customText: string,
  objectText: string,
): MatchSet {
  const toList = (text: string) =>
    text
      .split(/[\n,]/)
      .map((item) => item.trim())
      .filter((item) => item.length > 0);
  return { custom: toList(customText), object: toList(objectText) };
}

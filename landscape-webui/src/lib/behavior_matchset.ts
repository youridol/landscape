export interface MatchSetInput {
  custom?: string[];
  object?: string[];
}

export interface CanonicalMatchSet {
  custom: string[];
  object: string[];
}

function normalize_list(list?: string[]): string[] {
  return Array.from(new Set(list ?? [])).sort();
}

export function normalizeMatchSet(matchSet: MatchSetInput): CanonicalMatchSet {
  return {
    custom: normalize_list(matchSet.custom),
    object: normalize_list(matchSet.object),
  };
}

export function canonicalMatchset(matchSet: MatchSetInput): string {
  return JSON.stringify(normalizeMatchSet(matchSet));
}

export function isMatchSetAny(matchSet: MatchSetInput): boolean {
  return (
    (matchSet.custom ?? []).length === 0 && (matchSet.object ?? []).length === 0
  );
}

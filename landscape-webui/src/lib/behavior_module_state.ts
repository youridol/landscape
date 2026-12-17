export type BehaviorModuleViewState =
  "loading" | "denied" | "error" | "empty" | "ready";

export interface BehaviorModuleStateInput {
  loading: boolean;
  hasError: boolean;
  errorStatus?: number | null;
  capabilityCount?: number | null;
  denied?: boolean;
}

/** 二级 tab 的六态判定：loading → denied → error → empty → ready。 */
export function deriveBehaviorModuleViewState(
  input: BehaviorModuleStateInput,
): BehaviorModuleViewState {
  if (input.loading) return "loading";
  if (input.hasError) {
    return input.denied ||
      input.errorStatus === 401 ||
      input.errorStatus === 403
      ? "denied"
      : "error";
  }
  if (!input.capabilityCount || input.capabilityCount <= 0) return "empty";
  return "ready";
}

/** 从 axios 风格异常里取 HTTP 状态码（401/403 → 无权限）。 */
export function extractHttpStatus(err: unknown): number | null {
  const e = err as
    { response?: { status?: number }; status?: number } | null | undefined;
  return e?.response?.status ?? e?.status ?? null;
}

/**
 * 无权限判定：interceptor 在 401/403 时 reject 的是 `response.data`
 * （`{error_id, message, args}`，没有 status），所以还要看 error_id。
 */
export function isDeniedError(err: unknown): boolean {
  const e = err as
    | { error_id?: string; status?: number; response?: { status?: number } }
    | null
    | undefined;
  const status = e?.response?.status ?? e?.status;
  if (status === 401 || status === 403) return true;
  const id = (e?.error_id ?? "").toLowerCase();
  return (
    id.startsWith("auth.") ||
    id.includes("forbidden") ||
    id.includes("permission")
  );
}

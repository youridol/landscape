import { describe, expect, it } from "vitest";
import {
  deriveBehaviorModuleViewState,
  extractHttpStatus,
  isDeniedError,
} from "./behavior_module_state";

describe("behavior module view state", () => {
  it("loading wins over everything", () => {
    expect(
      deriveBehaviorModuleViewState({
        loading: true,
        hasError: true,
        errorStatus: 500,
      }),
    ).toBe("loading");
  });

  it("401 / 403 become denied", () => {
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: true,
        errorStatus: 401,
      }),
    ).toBe("denied");
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: true,
        errorStatus: 403,
      }),
    ).toBe("denied");
  });

  it("other errors become error", () => {
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: true,
        errorStatus: 500,
      }),
    ).toBe("error");
    expect(
      deriveBehaviorModuleViewState({ loading: false, hasError: true }),
    ).toBe("error");
  });

  it("zero capabilities become empty, non-zero ready", () => {
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: false,
        capabilityCount: 0,
      }),
    ).toBe("empty");
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: false,
        capabilityCount: 3,
      }),
    ).toBe("ready");
  });

  it("extractHttpStatus reads response.status then status", () => {
    expect(extractHttpStatus({ response: { status: 403 } })).toBe(403);
    expect(extractHttpStatus({ status: 401 })).toBe(401);
    expect(extractHttpStatus(new Error("boom"))).toBe(null);
  });

  it("isDeniedError reads error_id because interceptor drops status", () => {
    expect(isDeniedError({ error_id: "auth.unauthorized" })).toBe(true);
    expect(isDeniedError({ error_id: "auth.forbidden" })).toBe(true);
    expect(isDeniedError({ error_id: "service.invalid_config" })).toBe(false);
    expect(isDeniedError(new Error("boom"))).toBe(false);
  });

  it("denied flag drives the denied state", () => {
    expect(
      deriveBehaviorModuleViewState({
        loading: false,
        hasError: true,
        denied: true,
      }),
    ).toBe("denied");
  });
});

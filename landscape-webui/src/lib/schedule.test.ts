import { describe, expect, it } from "vitest";
import { format_schedule, hhmm_to_minute, minute_to_hhmm } from "./schedule";

describe("weekly schedule helpers", () => {
  it("formats an empty schedule as always on", () => {
    expect(format_schedule([])).toBe("全天");
    expect(format_schedule(undefined)).toBe("全天");
  });

  it("formats a weekly window in hh:mm", () => {
    expect(
      format_schedule([
        { days: ["mon", "wed"], start_minute: 480, end_minute: 1080 },
      ]),
    ).toBe("周一、周三 08:00-18:00");
  });

  it("roundtrips hh:mm minutes and rejects invalid text", () => {
    expect(hhmm_to_minute("08:00")).toBe(480);
    expect(minute_to_hhmm(1080)).toBe("18:00");
    expect(hhmm_to_minute("24:00")).toBeNull();
    expect(hhmm_to_minute("nope")).toBeNull();
  });
});

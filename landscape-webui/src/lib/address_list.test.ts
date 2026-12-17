import { describe, expect, it } from "vitest";
import {
  add_address_token,
  invalid_address_tokens,
  is_valid_address_token,
  merge_address_text,
  remove_address_token,
  split_address_tokens,
} from "./address_list";

describe("address list editor helpers", () => {
  it("splits batch-pasted lines and commas", () => {
    expect(
      split_address_tokens("10.0.0.1\n10.0.0.0/8, aa:bb:cc:dd:ee:ff"),
    ).toEqual(["10.0.0.1", "10.0.0.0/8", "aa:bb:cc:dd:ee:ff"]);
  });

  it("accepts ip, cidr, mac and group ids; rejects junk", () => {
    expect(is_valid_address_token("10.0.0.1")).toBe(true);
    expect(is_valid_address_token("10.0.0.0/8")).toBe(true);
    expect(is_valid_address_token("aa:bb:cc:dd:ee:ff")).toBe(true);
    expect(is_valid_address_token("ipmac:printers")).toBe(true);
    expect(is_valid_address_token("not-an-ip")).toBe(false);
    expect(invalid_address_tokens("10.0.0.1 not-an-ip")).toEqual(["not-an-ip"]);
  });

  it("adds, dedupes and removes entries without losing the rest", () => {
    const one = add_address_token("", "10.0.0.1");
    expect(one).toBe("10.0.0.1");
    expect(add_address_token(one, "10.0.0.1")).toBe("10.0.0.1");
    expect(add_address_token(one, "10.0.0.2")).toBe("10.0.0.1\n10.0.0.2");
    expect(remove_address_token("10.0.0.1\n10.0.0.2", "10.0.0.1")).toBe(
      "10.0.0.2",
    );
  });

  it("merges a batch paste into the current list without duplicates", () => {
    expect(merge_address_text("10.0.0.1", "10.0.0.1\n10.0.0.2")).toBe(
      "10.0.0.1\n10.0.0.2",
    );
  });
});

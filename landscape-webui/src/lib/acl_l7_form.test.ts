import { describe, expect, it } from "vitest";
import {
  matchset_custom_to_text,
  matchset_object_to_text,
  text_to_matchset,
} from "./acl_l7_form";

describe("acl_l7 edit form roundtrip", () => {
  it("keeps both custom and object sources when refilling the edit form", () => {
    const matchSet = { custom: ["custom-a", "custom-b"], object: ["geoip:cn"] };
    const customText = matchset_custom_to_text(matchSet);
    const objectText = matchset_object_to_text(matchSet);
    expect(customText).toBe("custom-a\ncustom-b");
    expect(objectText).toBe("geoip:cn");
    expect(text_to_matchset(customText, objectText)).toEqual(matchSet);
  });
});

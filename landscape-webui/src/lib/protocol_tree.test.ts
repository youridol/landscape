import { describe, expect, it } from "vitest";
import type { ProtocolTreeResponse } from "@landscape-router/types/api/schemas";
import {
  collectProtocolNames,
  filterProtocolTree,
  isAllProtocols,
  nodeSelectionState,
  protocolDisplay,
} from "./protocol_tree";

const tree: ProtocolTreeResponse = {
  version: "2026-12-17",
  groups: [
    {
      id: "g.video",
      name: "视频",
      children: [
        { id: "p.video.short", name: "短视频", group_ids: ["g.video"] },
        { id: "p.video.long", name: "长视频", group_ids: ["g.video"] },
      ],
    },
    {
      id: "g.social",
      name: "社交通信",
      children: [
        { id: "p.social.chat", name: "即时通讯", group_ids: ["g.social"] },
      ],
    },
  ],
  leaves: [
    { id: "p.video.short", name: "短视频", group_ids: ["g.video"] },
    { id: "p.video.long", name: "长视频", group_ids: ["g.video"] },
    { id: "p.social.chat", name: "即时通讯", group_ids: ["g.social"] },
  ],
};

describe("protocol tree helpers", () => {
  it("search keeps ancestor groups", () => {
    const result = filterProtocolTree(tree, "短视频");
    expect(result.groups).toHaveLength(1);
    expect(result.groups[0].id).toBe("g.video");
    expect(result.groups[0].children).toHaveLength(1);
    expect(result.groups[0].children[0].id).toBe("p.video.short");
  });

  it("empty selection means all protocols", () => {
    expect(isAllProtocols([])).toBe(true);
    expect(isAllProtocols(["g.video"])).toBe(false);
    expect(protocolDisplay(tree, [])).toBe("所有协议");
    expect(protocolDisplay(tree, ["p.video.short"])).toBe("短视频");
  });

  it("resolves group and leaf names from stable ids", () => {
    expect(collectProtocolNames(tree, ["g.social", "p.video.short"])).toEqual([
      "社交通信",
      "短视频",
    ]);
  });

  it("reports parent checkbox half-check state", () => {
    const video = tree.groups[0];
    expect(nodeSelectionState(video, [])).toBe("unchecked");
    expect(nodeSelectionState(video, ["p.video.short"])).toBe("indeterminate");
    expect(nodeSelectionState(video, ["p.video.short", "p.video.long"])).toBe(
      "checked",
    );
    expect(nodeSelectionState(video, ["g.video"])).toBe("checked");
  });
});

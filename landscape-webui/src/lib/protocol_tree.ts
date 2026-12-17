import type {
  ProtocolLeaf,
  ProtocolTreeGroup,
  ProtocolTreeResponse,
} from "@landscape-router/types/api/schemas";

export function filterProtocolTree(
  tree: ProtocolTreeResponse,
  keyword: string,
): ProtocolTreeResponse {
  const needle = keyword.trim().toLowerCase();
  if (!needle) {
    return tree;
  }
  const groups: ProtocolTreeGroup[] = [];
  for (const group of tree.groups) {
    if (group.name.toLowerCase().includes(needle)) {
      groups.push(group);
      continue;
    }
    const children = group.children.filter((leaf) =>
      leaf.name.toLowerCase().includes(needle),
    );
    if (children.length > 0) {
      groups.push({ ...group, children });
    }
  }
  return { ...tree, groups };
}

export function collectProtocolNames(
  tree: ProtocolTreeResponse | null | undefined,
  ids: string[],
): string[] {
  if (!tree) {
    return ids;
  }
  const names: string[] = [];
  for (const id of ids) {
    for (const group of tree.groups) {
      if (group.id === id) {
        names.push(group.name);
      }
      for (const leaf of group.children) {
        if (leaf.id === id) {
          names.push(leaf.name);
        }
      }
    }
  }
  return names;
}

export function isAllProtocols(ids: string[]): boolean {
  return ids.length === 0;
}

export function protocolDisplay(
  tree: ProtocolTreeResponse | null | undefined,
  ids: string[],
  resolvedNames?: string[],
): string {
  if (isAllProtocols(ids)) {
    return "所有协议";
  }
  if (resolvedNames && resolvedNames.length > 0) {
    return resolvedNames.join(", ");
  }
  return collectProtocolNames(tree, ids).join(", ");
}

export function leafIdsOf(group: ProtocolTreeGroup): string[] {
  return group.children.map((leaf: ProtocolLeaf) => leaf.id);
}

export function nodeSelectionState(
  node: ProtocolTreeGroup,
  selectedIds: string[],
): "checked" | "indeterminate" | "unchecked" {
  if (selectedIds.includes(node.id)) {
    return "checked";
  }
  const selectedLeaves = leafIdsOf(node).filter((id) =>
    selectedIds.includes(id),
  );
  if (selectedLeaves.length === 0) {
    return "unchecked";
  }
  if (selectedLeaves.length === node.children.length) {
    return "checked";
  }
  return "indeterminate";
}

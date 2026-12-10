// Geo 来源选择器的公共工具。
//
// 本文件是**整文件 overlay**：由 landscape_ota/scripts/47-patch-webui.sh 覆盖到
// build/webui/landscape-webui/src/lib/geo_utils.ts。上游改动会被这里盖掉，
// 所以 47 在覆盖前会断言上游仍导出 renderGeoSelectLabel / sortGeoKeys 两个符号，
// 少一个就 die（上游漂移了，不能静默覆盖）。
//
// 与上游的差异只有 renderGeoSelectLabel 的排版（本次修复）：
//   上游把宽度上限加在 n-tag 外层（maxWidth:80px），但标签内层的文字 div 是
//   「由内容撑开的块」——它自己的盒子就是 190px 宽，overflow:hidden 框的是一个
//   190px 的盒子，等于没裁。于是源名文字横向溢出到 ⇒ 右侧 key 的位置，两段文字
//   叠在一起（真机实测：标签外框 80px / 文字盒 189.9px / key 左沿在标签左沿 +88px，
//   重叠约 109px）。
//
//   修法是把「限宽」落到文字盒自己身上：maxWidth:100% + overflow:hidden 在同一个
//   元素上，省略号才会真正生效；key 侧补 minWidth:0（flex 子项默认 min-width:auto
//   不肯收缩，长 key 同样会顶破布局）。

import type { GeoFileCacheKey } from "@landscape-router/types/api/schemas";
import { SelectOption } from "naive-ui";
import { h } from "vue";

/**
 * Sorts GeoFileCacheKey results by relevance to the query.
 * 1. Exact match (Key)
 * 2. Starts with (Key)
 * 3. Alphabetical (Key, then Name)
 */
export function sortGeoKeys(
  results: GeoFileCacheKey[],
  query: string,
): GeoFileCacheKey[] {
  const q = (query || "").toUpperCase();
  if (!results) return [];

  return results.sort((a, b) => {
    const keyA = (a.key || "").toUpperCase();
    const keyB = (b.key || "").toUpperCase();
    const nameA = a.name || "";
    const nameB = b.name || "";

    // 1. Exact match
    if (keyA === q && keyB !== q) return -1;
    if (keyA !== q && keyB === q) return 1;

    // 2. Starts with
    const startA = keyA.startsWith(q);
    const startB = keyB.startsWith(q);
    if (startA && !startB) return -1;
    if (!startA && startB) return 1;

    // 3. Alphabetical
    return keyA.localeCompare(keyB) || nameA.localeCompare(nameB);
  });
}

// 源名标签的宽度上限（px）。上游是 80，只能显示 "geosite-"；120 能看清是哪个数据源。
const SOURCE_TAG_MAX_WIDTH = 120;
// 源名与 key 之间的固定间距（px）。验证脚本按这个值断言「不压字」。
const SOURCE_KEY_GAP = 8;

/**
 * 源名小标签（灰底胶囊）。
 *
 * 为什么不用 n-tag：NGTag 内部是「inline-flex 根 → flex 子项 content → 你的文字」，
 * 那个 flex 子项默认 min-width:auto，宽度由内容撑开 —— 我们在里面写
 * maxWidth:100% 时，100% 指的是这个已经被撑到 190px 的盒子，等于没限。
 * 真机实测就是这么回事（标签外框 80px、内层文字盒 189.9px）。
 * 这里用一个自带裁切的 span：限宽、overflow、ellipsis 全在同一个元素上，
 * 盒子宽度才真的被压住，右侧 key 才不会被压。
 *
 * 底色用中性半透明而不是 naive-ui 的主题变量：选项行在深/浅两个主题下底色不同，
 * 固定灰在当前底色上都能看清，且不会被某个主题的 --n-color 变成和底色一样（等于隐形）。
 */
const sourceTag = (name: string) =>
  h(
    "span",
    {
      style: {
        display: "inline-block",
        flexShrink: 0,
        maxWidth: `${SOURCE_TAG_MAX_WIDTH}px`,
        marginRight: `${SOURCE_KEY_GAP}px`,
        padding: "0 6px",
        borderRadius: "4px",
        fontSize: "12px",
        lineHeight: "18px",
        background: "rgba(128, 128, 128, 0.24)",
        overflow: "hidden",
        textOverflow: "ellipsis",
        whiteSpace: "nowrap",
      },
      title: name, // 悬停看全名
    },
    { default: () => name },
  );

/**
 * Renders the select option label: source tag on the LEFT, key on the RIGHT.
 * 两段文字各自裁剪，任何长度都不许互相压住。
 */
export const renderGeoSelectLabel = (option: SelectOption) => {
  const data = option.data as GeoFileCacheKey | undefined;

  // Fallback if data is missing (e.g., when Select creates a fallback option for a value not in list)
  if (!data || !data.name) {
    return h("span", {}, { default: () => option.label });
  }

  return h(
    "div",
    {
      style: {
        display: "flex",
        alignItems: "center",
        width: "100%",
        minWidth: 0,
        overflow: "hidden", // Ensure container doesn't overflow
      },
    },
    [
      // Source tag (Left)
      sourceTag(data.name),
      // Key (Right)
      h(
        "span",
        {
          style: {
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
            minWidth: 0, // flex 子项默认 min-width:auto，不补会长 key 顶破
            flex: 1, // Take remaining space
          },
          title: option.label as string, // Tooltip
        },
        { default: () => option.label },
      ),
    ],
  );
};

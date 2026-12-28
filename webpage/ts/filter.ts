//! 过滤语义的纯函数。
//!
//! 排序与全量数据在构建期（`build.rs`）完成，运行期只回答「这个条目当前是否应当显示」。
//! 筛选按 facet 分组（机制标签 / 岗位方向 / 优先级…）：**组内 OR、组间 AND**；
//! 某组一个都没勾 → 该组内所有条目都不可见（沿用旧实现「全部取消勾选 → 什么都不显示」）。
//! 不触碰 DOM，便于用 `node --test` 直接覆盖。

/**
 * 归一化搜索关键字：去掉首尾空白并转小写。
 *
 * 对应 Rust 侧的 `query.trim().to_lowercase()`。
 */
export function normalizeQuery(raw: string): string {
  return raw.trim().toLowerCase();
}

/**
 * 关键字是否命中名称。
 *
 * 关键字为空（或仅含空白）时视为命中（即不按关键字过滤）；否则做**大小写不敏感**的
 * 子串匹配。`nameLower` 为构建期预计算好的小写名称串（渲染进 HTML 的 `data-name`）。
 */
export function matchesQuery(rawQuery: string, nameLower: string): boolean {
  const needle = normalizeQuery(rawQuery);
  return needle.length === 0 || nameLower.includes(needle);
}

/** 把 `data-<facet>`（`|` 分隔）拆成取值数组；空串得到空数组（不是 `['']`）。 */
export function splitFacet(raw: string): string[] {
  return raw.length === 0 ? [] : raw.split('|');
}

/**
 * 某一组 facet 的筛选：条目只要带「任一」被勾选的值就保留（OR 语义）。
 *
 * `checked` 为空集合时返回 false：整组取消勾选意味着什么都不显示。
 */
export function matchesFacet(values: readonly string[], checked: ReadonlySet<string>): boolean {
  return values.some((value) => checked.has(value));
}

/**
 * 游戏条目是否可见：名称命中关键字 **且** 每个「页面上存在的 facet 组」都至少命中一个值。
 *
 * @param nameLower 构建期预计算的小写名称串（`data-name`）
 * @param facets    条目各 facet 的取值；键是组名，对应 HTML 上的 `data-<组名>`
 * @param query     搜索框里的关键字
 * @param checked   各组已勾选的取值；只应包含**页面上真实渲染、且被部分勾选**的组
 *                  （整组全选 = 不筛这一组，由调用方剔除，见 `site.ts`）
 */
export function isGameVisible(
  nameLower: string,
  facets: Readonly<Record<string, readonly string[]>>,
  query: string,
  checked: ReadonlyMap<string, ReadonlySet<string>>,
): boolean {
  if (!matchesQuery(query, nameLower)) return false;
  for (const [facet, selected] of checked) {
    if (!matchesFacet(facets[facet] ?? [], selected)) return false;
  }
  return true;
}

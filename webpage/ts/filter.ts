//! 过滤语义的纯函数。
//!
//! 与旧 Rust 前端 `src/data.rs` 的检索规则逐条对齐：排序与全量数据在构建期
//! （`build.rs`）完成，运行期只回答「这个条目当前是否应当显示」。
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
 * 关键字为空（或仅含空白）时视为命中（即不按关键字过滤）；
 * 否则做**大小写不敏感**的子串匹配。`nameLower` 为构建期预计算好的小写名称
 * （渲染进 HTML 的 `data-name` 属性）。
 */
export function matchesQuery(rawQuery: string, nameLower: string): boolean {
  const needle = normalizeQuery(rawQuery);
  return needle.length === 0 || nameLower.includes(needle);
}

/** 把 `data-tags`（`|` 分隔）拆成标签数组；空串得到空数组。 */
export function splitTags(raw: string): string[] {
  return raw.length === 0 ? [] : raw.split('|');
}

/**
 * 标签筛选：条目只要带「任一」被勾选的标签就保留（OR 语义）。
 *
 * 与旧 `filter_games` 的第二层 `filter` 等价：`checked` 为空集合时返回 false
 * （全部取消勾选 → 什么都不显示）。
 */
export function matchesAnyTag(tags: readonly string[], checked: ReadonlySet<string>): boolean {
  return tags.some((tag) => checked.has(tag));
}

/**
 * 游戏条目是否可见：名称命中关键字 **且** 至少一个标签被勾选。
 *
 * 与旧 `filter_games` 串联的两个 `filter` 一致（两条件取交集）。
 */
export function isGameVisible(
  nameLower: string,
  tagsRaw: string,
  query: string,
  checked: ReadonlySet<string>,
): boolean {
  return matchesQuery(query, nameLower) && matchesAnyTag(splitTags(tagsRaw), checked);
}

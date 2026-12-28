//! 站点交互入口（由 esbuild 打包为 `assets/site.js`，仅三个内页引用）。
//!
//! 列表内容与排序全部在构建期（`build.rs`）预渲染进 HTML；这里只负责按
//! 搜索框 / facet 复选框切换条目的 `hidden` 与更新计数。卡片的折叠由原生
//! `<details>` 完成，不需要脚本。

import { isGameVisible, matchesQuery, splitFacet } from './filter.ts';

/** 知识库页：按书名过滤书籍卡片。 */
function initKnowledge(): void {
  const input = document.querySelector<HTMLInputElement>('.kb-search');
  if (!input) return;

  const cards = Array.from(document.querySelectorAll<HTMLElement>('.kb-grid .book-card'));
  const grid = document.querySelector<HTMLElement>('.kb-grid');
  const empty = document.querySelector<HTMLElement>('.kb-empty');

  const apply = (): void => {
    let shown = 0;
    for (const card of cards) {
      const visible = matchesQuery(input.value, card.dataset['name'] ?? '');
      card.hidden = !visible;
      if (visible) shown += 1;
    }
    // 无匹配时与旧页面一致：只显示空态提示，不显示网格
    if (empty) empty.hidden = shown !== 0;
    if (grid) grid.hidden = shown === 0;
  };

  input.addEventListener('input', apply);
  apply();
}

/** 项目页：按项目名过滤条目。 */
function initProjects(): void {
  const input = document.querySelector<HTMLInputElement>('.projects-search');
  if (!input) return;

  const items = Array.from(document.querySelectorAll<HTMLElement>('.projects-list .projects-item'));
  const list = document.querySelector<HTMLElement>('.projects-list');
  const empty = document.querySelector<HTMLElement>('.projects-empty');

  const apply = (): void => {
    let shown = 0;
    for (const item of items) {
      const visible = matchesQuery(input.value, item.dataset['name'] ?? '');
      item.hidden = !visible;
      if (visible) shown += 1;
    }
    if (empty) empty.hidden = shown !== 0;
    if (list) list.hidden = shown === 0;
  };

  input.addEventListener('input', apply);
  apply();
}

/** 游戏评价页：关键字 + facet 复选框筛选与计数。 */
function initGames(): void {
  const input = document.querySelector<HTMLInputElement>('.games-search');
  if (!input) return;

  const rows = Array.from(document.querySelectorAll<HTMLElement>('.games-item'));
  const boxes = Array.from(
    document.querySelectorAll<HTMLInputElement>('.games-facet input[type="checkbox"]'),
  );
  const list = document.querySelector<HTMLElement>('.games-list');
  const empty = document.querySelector<HTMLElement>('.games-empty');
  const countShown = document.querySelector<HTMLElement>('.games-count-shown');
  const countTotal = document.querySelector<HTMLElement>('.games-count-total');
  const countWrap = document.querySelector<HTMLElement>('.games-count');
  const total = rows.length;

  // 页面上真实渲染出来的组名：只按这些组过滤，没渲染的组不能参与（否则会被一律判否）
  const facetKeys = new Set<string>();
  // 每组有多少个复选框：用来判断「整组全选」= 该组不参与筛选
  const groupSizes = new Map<string, number>();
  for (const box of boxes) {
    const facet = box.dataset['facet'];
    if (facet === undefined) continue;
    facetKeys.add(facet);
    groupSizes.set(facet, (groupSizes.get(facet) ?? 0) + 1);
  }

  const apply = (): void => {
    // 每组已勾选的取值：组名取复选框的 data-facet，取值取 data-value
    const selectedByFacet = new Map<string, Set<string>>();
    for (const box of boxes) {
      const facet = box.dataset['facet'];
      const value = box.dataset['value'];
      if (facet === undefined) continue;
      const selected = selectedByFacet.get(facet) ?? new Set<string>();
      if (box.checked && value !== undefined) selected.add(value);
      selectedByFacet.set(facet, selected);
    }

    // 整组全选视为「不筛这一组」：否则没填该字段的卡片（例如没有 play_status）会被默认藏掉；
    // 整组全不选则保留空集合 → 该组什么都不显示（沿用旧行为）。
    const checked = new Map<string, Set<string>>();
    for (const [facet, selected] of selectedByFacet) {
      if (selected.size === (groupSizes.get(facet) ?? 0)) continue;
      checked.set(facet, selected);
    }

    let shown = 0;
    for (const row of rows) {
      const data = row.dataset;
      const facets: Record<string, readonly string[]> = {};
      for (const key of facetKeys) facets[key] = splitFacet(data[key] ?? '');
      const visible = isGameVisible(data['name'] ?? '', facets, input.value, checked);
      row.hidden = !visible;
      if (visible) shown += 1;
    }

    if (empty) empty.hidden = shown !== 0;
    if (list) list.hidden = shown === 0;
    if (countShown) countShown.textContent = String(shown);
    if (countTotal) countTotal.textContent = String(total);
    if (countWrap) countWrap.title = `当前筛选出 ${shown} 个，共 ${total} 个`;
  };

  for (const box of boxes) box.addEventListener('change', apply);
  input.addEventListener('input', apply);

  // 「拆解 →」链接就放在 `<summary>` 里：拦住冒泡，避免点链接时顺带把卡片折叠（随后正常跳到拆解页）
  for (const link of document.querySelectorAll<HTMLElement>('.game-breakdown')) {
    link.addEventListener('click', (event) => event.stopPropagation());
  }

  apply();
}

initKnowledge();
initProjects();
initGames();

//! 站点交互入口（由 esbuild 打包为 `assets/site.js`，仅三个内页引用）。
//!
//! 列表内容与排序全部在构建期（`build.rs`）预渲染进 HTML；这里只负责按
//! 搜索框 / 标签复选框切换条目的 `hidden`、更新计数与「?」解释浮层。

import { isGameVisible, matchesQuery } from './filter.ts';

/**
 * 「?」浮层与视口底部的距离小于该像素时改为向上弹出，避免被视口底缘裁掉。
 * 与旧前端 `games.rs` 的 `TIP_FLIP_THRESHOLD` 保持一致。
 */
const TIP_FLIP_THRESHOLD = 200;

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

/** 游戏评价页：关键字 + 标签复选框（OR）筛选、计数与「?」解释浮层。 */
function initGames(): void {
  const page = document.querySelector<HTMLElement>('.games-page');
  const input = document.querySelector<HTMLInputElement>('.games-search');
  if (!page || !input) return;

  const rows = Array.from(document.querySelectorAll<HTMLElement>('.games-item'));
  const boxes = Array.from(
    document.querySelectorAll<HTMLInputElement>('.games-tag input[type="checkbox"]'),
  );
  const tagRows = Array.from(document.querySelectorAll<HTMLElement>('.games-tag-row'));
  const list = document.querySelector<HTMLElement>('.games-list');
  const empty = document.querySelector<HTMLElement>('.games-empty');
  const countShown = document.querySelector<HTMLElement>('.games-count-shown');
  const countTotal = document.querySelector<HTMLElement>('.games-count-total');
  const countWrap = document.querySelector<HTMLElement>('.games-count');
  const total = rows.length;

  const apply = (): void => {
    // 当前勾选集合：取复选框上的 data-tag（英文原名，与 games/*.toml 的 tags 一致）
    const checked = new Set<string>();
    for (const box of boxes) {
      const tag = box.dataset['tag'];
      if (box.checked && tag !== undefined) checked.add(tag);
    }

    let shown = 0;
    for (const row of rows) {
      const visible = isGameVisible(
        row.dataset['name'] ?? '',
        row.dataset['tags'] ?? '',
        input.value,
        checked,
      );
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

  // ---- 「?」解释浮层：同一时刻只开一个 ----
  const hideAllTips = (): void => {
    for (const row of tagRows) {
      const tip = row.querySelector<HTMLElement>('.games-tag-tip');
      const help = row.querySelector<HTMLElement>('.games-tag-help');
      if (tip) tip.hidden = true;
      if (help) help.setAttribute('aria-expanded', 'false');
    }
  };

  for (const row of tagRows) {
    const help = row.querySelector<HTMLElement>('.games-tag-help');
    const tip = row.querySelector<HTMLElement>('.games-tag-tip');
    if (!help || !tip) continue;

    help.setAttribute('aria-expanded', 'false');
    help.addEventListener('click', (event) => {
      // 阻止冒泡：否则会被外层「点击任意处收起」立刻关掉
      event.stopPropagation();
      const willOpen = tip.hidden;
      hideAllTips();
      if (!willOpen) return;
      // 点击点离视口底部不足阈值时改为向上弹，避免被底缘裁掉
      const flip = window.innerHeight - event.clientY < TIP_FLIP_THRESHOLD;
      tip.classList.toggle('games-tag-tip-up', flip);
      tip.hidden = false;
      help.setAttribute('aria-expanded', 'true');
    });
    // 点浮层内部（如选中文字）不关闭
    tip.addEventListener('click', (event) => event.stopPropagation());
  }

  // 点击页面任意处（含左右留白）收起浮层
  page.addEventListener('click', hideAllTips);

  apply();
}

initKnowledge();
initProjects();
initGames();

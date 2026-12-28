//! `filter.ts` 纯函数的单元测试（Node 内置 test runner 直接跑 .ts）。
//!
//! 运行：`npm test`（即 `node --test ts/*.test.ts`）。

import test from 'node:test';
import assert from 'node:assert/strict';

import {
  isGameVisible,
  matchesFacet,
  matchesQuery,
  normalizeQuery,
  splitFacet,
} from './filter.ts';

/** 关键字归一化：去首尾空白并转小写；纯空白归一化为空串。 */
test('normalizeQuery 去掉首尾空白并转小写', () => {
  assert.equal(normalizeQuery('  RUST '), 'rust');
  assert.equal(normalizeQuery('   '), '');
});

/** 空关键字（含纯空白）视为命中 = 不按关键字过滤。 */
test('matchesQuery 空关键字视为命中', () => {
  assert.equal(matchesQuery('', 'rust 实战'), true);
  assert.equal(matchesQuery('   ', 'rust 实战'), true);
});

/** 关键字匹配是大小写不敏感的子串匹配。 */
test('matchesQuery 大小写不敏感的子串匹配', () => {
  assert.equal(matchesQuery('  CELESTE ', 'celeste'), true);
  assert.equal(matchesQuery('stellaris', '群星 stellaris'), true);
  assert.equal(matchesQuery('zelda', 'celeste'), false);
});

/** `data-<facet>` 拆分：`|` 分隔；空串得到空数组（不是 `['']`）。 */
test('splitFacet 按 | 拆分且空串得到空数组', () => {
  assert.deepEqual(splitFacet('资源循环|长线养成'), ['资源循环', '长线养成']);
  assert.deepEqual(splitFacet('主拆解'), ['主拆解']);
  assert.deepEqual(splitFacet(''), []);
});

/** 组内 OR：条目只要带「任一」被勾选的取值就保留。 */
test('matchesFacet 任一取值被勾选即保留', () => {
  const checked = new Set(['长线养成']);
  assert.equal(matchesFacet(['资源循环', '长线养成'], checked), true);
  assert.equal(matchesFacet(['资源循环'], checked), false);
});

/** 整组一个都没勾时，组内任何条目都不显示（沿用旧页面「取消全部勾选 → 空白」）。 */
test('matchesFacet 全部未勾选时返回 false', () => {
  assert.equal(matchesFacet(['资源循环'], new Set<string>()), false);
});

/** 关键字与各 facet 组取交集：关键字命中 **且** 每组都命中才可见。 */
test('isGameVisible 同时要求关键字命中与每组都命中', () => {
  const facets = { mechanism: ['资源循环', '长线养成'], priority: ['主拆解'] };
  const checked = new Map<string, ReadonlySet<string>>([
    ['mechanism', new Set(['资源循环'])],
    ['priority', new Set(['主拆解', '补充案例'])],
  ]);

  assert.equal(isGameVisible('群星 stellaris', facets, '', checked), true);
  assert.equal(isGameVisible('群星 stellaris', facets, 'stellaris', checked), true);
  // 关键字不命中 → 不可见
  assert.equal(isGameVisible('群星 stellaris', facets, 'zelda', checked), false);

  // 机制标签组换成一个没人用过的取值 → 组内不命中 → 不可见
  const otherMechanism = new Map<string, ReadonlySet<string>>([
    ['mechanism', new Set(['关卡节奏'])],
    ['priority', new Set(['主拆解'])],
  ]);
  assert.equal(isGameVisible('群星 stellaris', facets, '', otherMechanism), false);

  // 某组一个都没勾（空集合）→ 不可见
  const noneChecked = new Map<string, ReadonlySet<string>>([['priority', new Set<string>()]]);
  assert.equal(isGameVisible('群星 stellaris', facets, '', noneChecked), false);
});

/** 条目缺少某组取值时，该组只要有勾选就判为不命中（不能因为缺属性而放行）。 */
test('isGameVisible 缺组取值时该组不命中', () => {
  const noMechanism = { priority: ['覆盖列表'] };
  const checked = new Map<string, ReadonlySet<string>>([['mechanism', new Set(['资源循环'])]]);

  assert.equal(isGameVisible('极品飞车14：热力追踪', noMechanism, '', checked), false);
  // 该组没有勾选值（集合为空）同样不命中
  const emptyGroup = new Map<string, ReadonlySet<string>>([['mechanism', new Set<string>()]]);
  assert.equal(isGameVisible('极品飞车14：热力追踪', noMechanism, '', emptyGroup), false);
});

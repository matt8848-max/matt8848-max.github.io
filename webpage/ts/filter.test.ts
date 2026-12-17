//! `filter.ts` 纯函数的单元测试（Node 内置 test runner 直接跑 .ts）。
//!
//! 运行：`npm test`（即 `node --test ts/*.test.ts`）。

import test from 'node:test';
import assert from 'node:assert/strict';

import {
  isGameVisible,
  matchesAnyTag,
  matchesQuery,
  normalizeQuery,
  splitTags,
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
  assert.equal(matchesQuery('rhythm', 'rhythm heaven'), true);
  assert.equal(matchesQuery('zelda', 'celeste'), false);
});

/** 标签筛选为 OR 语义：带「任一」已勾选标签即保留。 */
test('matchesAnyTag 任一标签被勾选即保留', () => {
  const checked = new Set(['Sports Games']);
  assert.equal(matchesAnyTag(['Rhythm Games', 'Sports Games'], checked), true);
  assert.equal(matchesAnyTag(['Rhythm Games'], checked), false);
});

/** 全部标签都未勾选时，任何条目都不显示。 */
test('matchesAnyTag 全部未勾选时返回 false', () => {
  assert.equal(matchesAnyTag(['Rhythm Games'], new Set<string>()), false);
});

/** `data-tags` 拆分：`|` 分隔；空串得到空数组（不是 `['']`）。 */
test('splitTags 按 | 拆分且空串得到空数组', () => {
  assert.deepEqual(splitTags('A|B'), ['A', 'B']);
  assert.deepEqual(splitTags('A'), ['A']);
  assert.deepEqual(splitTags(''), []);
});

/** 关键字与标签两个条件取交集（对应旧 Rust 的两层 filter）。 */
test('isGameVisible 同时要求关键字命中与任一标签被勾选', () => {
  const checked = new Set(['Rhythm Games']);
  assert.equal(isGameVisible('rhythm heaven', 'Rhythm Games', 'rhythm', checked), true);
  assert.equal(isGameVisible('混合类型', 'Rhythm Games|Sports Games', 'rhythm', checked), false);
  assert.equal(isGameVisible('celeste', 'Games That Are Fun to Control', '', checked), false);
  assert.equal(isGameVisible('celeste', 'Games That Are Fun to Control', '', new Set(['Games That Are Fun to Control'])), true);
});

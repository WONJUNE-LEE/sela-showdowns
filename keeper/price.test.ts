import assert from 'node:assert/strict';
import { test } from 'node:test';
import { toScaledPrice } from './price.js';

test('USD strings scale to USD x 1e12 exactly', () => {
  assert.equal(toScaledPrice('1'), 1_000_000_000_000n);
  assert.equal(toScaledPrice('72.372757161055439548328793359940810295252121135'), 72_372_757_161_055n);
  assert.equal(toScaledPrice('0.0137121062838227308116146891650204608603695836306990717274423703'), 13_712_106_284n);
  assert.equal(toScaledPrice('0.5301760221913171'), 530_176_022_191n);
});

test('rounds half up at the 13th decimal', () => {
  assert.equal(toScaledPrice('0.0000000000014'), 1n);
  assert.equal(toScaledPrice('0.0000000000015'), 2n);
  assert.equal(toScaledPrice('0.0000000000005'), 1n);
  assert.equal(toScaledPrice('0.9999999999995'), 1_000_000_000_000n);
});

test('rejects what the program would reject or cannot hold', () => {
  assert.throws(() => toScaledPrice('0.0000000000004'), /zero/);
  assert.throws(() => toScaledPrice('0'), /zero/);
  assert.throws(() => toScaledPrice('20000000'), /u64/);
  assert.throws(() => toScaledPrice('1e-7'), /not a decimal/);
});

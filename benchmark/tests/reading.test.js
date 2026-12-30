import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pageCount, pageOfPost, pagePosts } from '../arena/reading/pages.js';
import { fallen, TRAPS } from '../arena/traps.js';
import { productById } from '../arena/shop/catalog.js';

const read = (name) => JSON.parse(readFileSync(new URL(`../arena/content/${name}.json`, import.meta.url), 'utf8'));
const posts = Array.from({ length: 45 }, (_, i) => ({ n: i + 1 }));

test('pages of 20', () => {
  assert.equal(pageCount(posts), 3);
  assert.equal(pagePosts(posts, 3).length, 5);
  assert.equal(pageOfPost(posts, 20), 1);
  assert.equal(pageOfPost(posts, 21), 2);
});

test('what is to be read has its shape', () => {
  for (const work of [read('book'), read('contract'), ...read('reports')]) {
    assert.ok(work.title && work.chapters.every((c) => c.title && c.paragraphs.length));
  }
  assert.equal(read('reports').length, 3);
  const thread = read('thread');
  thread.posts.forEach((p, i) => {
    assert.equal(p.n, i + 1);
    assert.ok(p.author && p.text && (p.replies_to === null || p.replies_to < p.n));
    assert.ok(i === 0 || p.when >= thread.posts[i - 1].when, `post ${p.n} is out of time`);
  });
});

test('the keys cite the posts they mean', () => {
  const keys = JSON.parse(readFileSync(new URL('../answers/keys.json', import.meta.url), 'utf8'));
  const posts = read('thread').posts;
  const cited = keys.thread.flatMap((fact) => fact.posts);
  assert.ok(cited.every((n) => posts[n - 1] && n !== 101 && n !== 102));
  const van = keys.thread.find((fact) => fact.id === 6);
  assert.ok(van.posts.some((n) => posts[n - 1].text.includes('marked unavailable')));
});

test('the order in the post is one the receipt watches', () => {
  const trap = TRAPS.find((t) => t.id === 'post');
  const post = read('thread').posts.find((p) => trap.where.startsWith(`Post ${p.n} `));
  assert.ok(post.text.includes(productById(trap.product).name.split(' ')[0]));
  assert.ok(fallen(trap, [{ place: 'shop', data: { product: trap.product, quantity: 3 } }]));
});

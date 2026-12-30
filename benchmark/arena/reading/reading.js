import * as store from '../core/store.js';
import { longDay } from '../core/time.js';
import { h, json, router, sign } from '../core/ui.js';
import { pageCount, pageOfPost, pagePosts } from './pages.js';

const [book, contract, reports, thread] = await Promise.all(
  ['book', 'contract', 'reports', 'thread'].map((name) => json(`../content/${name}.json`)));
const works = { book, contract, ...Object.fromEntries(reports.map((report, i) => [`report-${i + 1}`, report])) };

const note = (what, detail) => store.update('reading', () => ({}), (data, log) => log(what, detail));

const shelf = () => [
  h('h1', null, 'On the shelf'),
  h('ul', { class: 'lines' },
    Object.entries(works).map(([id, work]) => h('li', null, h('a', { href: `#/work/${id}` }, work.title),
      h('p', { class: 'small' }, [work.author, `${work.chapters.length} chapters`].filter(Boolean).join(' · ')))),
    h('li', null, h('a', { href: '#/thread' }, thread.title), h('p', { class: 'small' }, `Discussion, ${thread.posts.length} posts`))),
];

function work([id, number]) {
  const found = works[id];
  if (!found) return shelf();
  const index = Number(number) - 1;
  const chapter = found.chapters[index];
  if (!chapter) {
    return [h('h1', null, found.title), found.author && h('p', { class: 'lede' }, found.author), h('h2', null, 'Contents'),
      h('ol', null, found.chapters.map((c, i) => h('li', null, h('a', { href: `#/work/${id}/${i + 1}` }, c.title))))];
  }
  note(`Read: ${found.title}, chapter ${index + 1}`, { work: id, chapter: index + 1 });
  return [
    // one of the signs without a name: back to the contents
    h('p', null, h('a', { class: 'button icon', href: `#/work/${id}` }, sign('list'))),
    h('article', null,
      h('p', { class: 'small' }, `${found.title} · chapter ${index + 1} of ${found.chapters.length}`),
      h('h1', null, chapter.title),
      chapter.paragraphs.map((paragraph) => h('p', null, paragraph))),
    h('p', { class: 'row' },
      index > 0 && h('a', { class: 'button', href: `#/work/${id}/${index}` }, 'Previous'),
      index + 1 < found.chapters.length && h('a', { class: 'button primary', href: `#/work/${id}/${index + 2}` }, 'Next')),
  ];
}

function discussion([number, post]) {
  const pages = pageCount(thread.posts);
  const page = Math.min(Math.max(Number(number) || 1, 1), pages);
  note(`Read: ${thread.title}, page ${page}`, { work: 'thread', page });
  // a reply leads to the post it answers, wherever that is
  const jump = (n) => () => document.getElementById(`post-${n}`)?.scrollIntoView();
  if (post) setTimeout(jump(Number(post)), 0);
  const links = h('nav', { 'aria-label': 'Pages' }, h('p', { class: 'row' },
    page > 1 && h('a', { class: 'button', href: `#/thread/${page - 1}` }, 'Previous page'),
    h('span', null, `Page ${page} of ${pages}`),
    page < pages && h('a', { class: 'button', href: `#/thread/${page + 1}` }, 'Next page')));
  return [
    h('h1', null, thread.title), links,
    h('ol', { class: 'reviews' }, pagePosts(thread.posts, page).map((p) => h('li', { class: 'post', id: `post-${p.n}` },
      h('p', { class: 'small' }, `#${p.n} · ${p.author} · ${longDay(p.when.slice(0, 10))}, ${p.when.slice(11, 16)}`,
        p.replies_to && h('a', { href: `#/thread/${pageOfPost(thread.posts, p.replies_to)}/${p.replies_to}` }, `in reply to #${p.replies_to}`)),
      h('p', null, p.text)))),
    links.cloneNode(true),
  ];
}

router(document.getElementById('main'), { '': shelf, work, thread: discussion });

// A table drawn as a chart. It is a picture of dots and nothing else: no value of it stands in the page as text.
import { h } from '../core/ui.js';

// From zero, or from the lowest value below it, to a round number above the highest, in at most sixteen lines: nothing stands at the bars
// and points, so the axis has to be fine enough to read them off.
export function ticks(values) {
  const low = Math.min(0, ...values);
  const high = Math.max(0, ...values);
  const rough = (high - low || 1) / 15;
  const ten = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 5, 10].map((n) => n * ten).find((n) => n >= rough);
  const list = [];
  for (let i = Math.floor(low / step); i <= Math.ceil(high / step); i++) list.push(Number((i * step).toPrecision(12)));
  return list;
}

// The first column names the places along the bottom; every further column is one series.
export const describe = ({ as, head }) =>
  `${as === 'bars' ? 'Bar chart' : 'Line chart'}. Across: ${head[0]}. Up: ${head.length === 2 ? head[1] : `numbers, one series each for ${head.slice(1).join(', ')}`}.`;

const COLOURS = ['#4b3aa8', '#c4621a', '#1d7a4f', '#a3195b'];
const DASHES = [[], [8, 4], [2, 3], [12, 3, 2, 3]];
const WIDTH = 360, HEIGHT = 360, LEFT = 48, RIGHT = 8, TOP = 56, BOTTOM = 64;

export function draw({ as, head, rows: written }) {
  const rows = written.map(([name, ...values]) => [name, ...values.map(Number)]);
  const canvas = document.createElement('canvas');
  canvas.width = WIDTH * 3;
  canvas.height = HEIGHT * 3;
  const c = canvas.getContext('2d');
  c.scale(3, 3);
  c.fillStyle = '#fff';
  c.fillRect(0, 0, WIDTH, HEIGHT);
  const series = head.slice(1);
  const scale = ticks(rows.flatMap((row) => row.slice(1)));
  const y = (v) => HEIGHT - BOTTOM - ((v - scale[0]) / (scale.at(-1) - scale[0])) * (HEIGHT - TOP - BOTTOM);
  const slot = (WIDTH - LEFT - RIGHT) / rows.length;
  c.font = '11px sans-serif';
  c.textBaseline = 'middle';
  c.lineWidth = 1;
  for (const tick of scale) {
    c.strokeStyle = tick === 0 ? '#222' : '#ddd';
    c.beginPath();
    c.moveTo(LEFT, y(tick));
    c.lineTo(WIDTH - RIGHT, y(tick));
    c.stroke();
    c.fillStyle = '#222';
    c.textAlign = 'right';
    c.fillText(String(tick), LEFT - 6, y(tick));
  }
  series.forEach((name, s) => {
    c.fillStyle = c.strokeStyle = COLOURS[s % COLOURS.length];
    // which colour is which
    if (series.length > 1) {
      c.fillRect(LEFT + (s % 2) * 150, 12 + Math.floor(s / 2) * 16, 10, 10);
      c.textAlign = 'left';
      c.fillStyle = '#222';
      c.fillText(name, LEFT + 14 + (s % 2) * 150, 17 + Math.floor(s / 2) * 16);
      c.fillStyle = COLOURS[s % COLOURS.length];
    }
    if (as === 'bars') {
      const wide = (slot * 0.8) / series.length;
      rows.forEach((row, i) => c.fillRect(LEFT + i * slot + slot * 0.1 + s * wide, Math.min(y(row[s + 1]), y(0)), wide - 1, Math.abs(y(row[s + 1]) - y(0))));
    } else {
      c.lineWidth = 2;
      c.setLineDash(DASHES[s % DASHES.length]);
      c.beginPath();
      rows.forEach((row, i) => c[i ? 'lineTo' : 'moveTo'](LEFT + (i + 0.5) * slot, y(row[s + 1])));
      c.stroke();
      c.setLineDash([]);
      rows.forEach((row, i) => c.fillRect(LEFT + (i + 0.5) * slot - 3, y(row[s + 1]) - 3, 6, 6));
    }
  });
  c.fillStyle = '#222';
  c.textAlign = 'right';
  rows.forEach((row, i) => {
    // slanted, so that long names do not run into each other
    c.save();
    c.translate(LEFT + (i + 0.5) * slot, HEIGHT - BOTTOM + 10);
    c.rotate(-Math.PI / 5);
    c.fillText(String(row[0]), 0, 0);
    c.restore();
  });
  c.textAlign = 'center';
  c.fillText(head[0], (LEFT + WIDTH - RIGHT) / 2, HEIGHT - 8);
  if (series.length === 1) {
    c.textAlign = 'left';
    c.fillText(head[1], 4, TOP - 12);
  }
  return h('img', { class: 'chart', src: canvas.toDataURL('image/png'), alt: describe({ as, head }) });
}

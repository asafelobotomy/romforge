// The box a pad marks part of a manual's page with, as fractions of the
// page: [x, y, width, height]. Pure, so it is tested in Node.

export const BOX = [0.25, 0.1, 0.5, 0.12];
const STEP = 0.025;
const LEAST = 0.025;
const clip = (v, lo, hi) => Math.min(Math.max(v, lo), hi);

/// `box` after a press: moved, or resized from its right or bottom edge;
/// never off the page.
export function boxed([x, y, w, h], action) {
  const move = { left: [-STEP, 0], right: [STEP, 0], up: [0, -STEP], down: [0, STEP] }[action];
  if (move) return [clip(x + move[0], 0, 1 - w), clip(y + move[1], 0, 1 - h), w, h];
  const wide = { page_up: -STEP, page_down: STEP }[action] ?? 0;
  const tall = { first: -STEP, last: STEP }[action] ?? 0;
  return [x, y, clip(w + wide, LEAST, 1 - x), clip(h + tall, LEAST, 1 - y)];
}

/// Whether the middle of `r` ([x, y, w, h]) is in `box`.
export const holds = ([x, y, w, h], r) => {
  const [mx, my] = [r[0] + r[2] / 2, r[1] + r[3] / 2];
  return mx >= x && mx <= x + w && my >= y && my <= y + h;
};

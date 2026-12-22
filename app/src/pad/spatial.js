// Where a d-pad press goes on the desktop: the nearest thing that way.
// Pure (rectangles in, an index out), so it is tested in Node.

const mid = (a, b) => (a + b) / 2;

// `r` seen along `dir` from `from`: { gap: how far on, side: how far it
// is beside the way (0 when they overlap), off: between the centres
// across the way }, or null when it isn't that way at all. Neighbours may
// overlap a little (a focus ring, a text line taller than its button).
function seen(from, r, dir) {
  const v = dir === "up" || dir === "down";
  const [a0, a1, b0, b1] = v ? [from.top, from.bottom, r.top, r.bottom] : [from.left, from.right, r.left, r.right];
  const [c0, c1, d0, d1] = v ? [from.left, from.right, r.left, r.right] : [from.top, from.bottom, r.top, r.bottom];
  const slack = Math.min(a1 - a0, b1 - b0) * 0.3;
  const on = dir === "down" || dir === "right" ? b0 - a1 : a0 - b1;
  if (on < -slack) return null;
  return { gap: Math.max(0, on), side: Math.max(0, d0 - c1, c0 - d1), off: Math.abs(mid(c0, c1) - mid(d0, d1)) };
}

// The best of `items` ({ rect, near }) from `from` along `dir`, or -1.
// `near`: in the same part of the screen as `from`. There, up and down
// take the next line even when it starts further aside, and left and right
// stay on the line; in another part, what lies straight ahead wins.
export function nearest(from, items, dir) {
  const v = dir === "up" || dir === "down";
  let best = -1;
  let least = Infinity;
  let alone = -1;
  let first = Infinity;
  items.forEach(({ rect, near }, i) => {
    const s = seen(from, rect, dir);
    if (!s || (!v && near && s.side > 0)) return;
    const aside = v && near ? Math.min(s.side * 0.5, 160) : s.side * (v ? 1 : 2);
    const score = s.gap + aside + s.off * 0.05;
    if (score < least) [best, least] = [i, score];
    if (v && near && s.gap < first && lonely(rect, i)) [alone, first] = [i, s.gap];
  });
  return alone >= 0 && best >= 0 && first < seen(from, items[best].rect, dir).gap ? alone : best;

  // Nothing beside it: left and right would never come to it, so up and
  // down don't pass it by, however far aside it is.
  function lonely(r, i) {
    const level = (o) => o.top < r.bottom && o.bottom > r.top;
    return !level(from) && !items.some((o, j) => j !== i && o.near && level(o.rect));
  }
}

// The one of `rects` whose centre is closest to `from`'s: where the focus
// goes when what had it is gone. -1 for none.
export function closest(from, rects) {
  let best = -1;
  let least = Infinity;
  rects.forEach((r, i) => {
    const d = Math.hypot(mid(r.left, r.right) - mid(from.left, from.right), mid(r.top, r.bottom) - mid(from.top, from.bottom));
    if (d < least) [best, least] = [i, d];
  });
  return best;
}

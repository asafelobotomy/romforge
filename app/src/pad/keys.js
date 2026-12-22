// The desktop's on-screen keyboard for a pad: its keys, and what a press
// does to the text. Pure, so it is tested in Node.

const row = (s) => [...s];
const FOOT = ["shift", "signs", "left", "space", "right", "delete", "done"];
const LETTERS = [row("1234567890"), row("qwertyuiop"), row("asdfghjkl'"), row("zxcvbnm,.-"), row("/_:~@{}()&"), FOOT];
const SIGNS = [row("!\"#$%^*+=?"), row("[]<>|\\;`€£"), row("àáâäãåæçßñ"), row("èéêëìíîïœø"), row("òóôöõùúûüÿ"), FOOT];
const DIGITS = [row("123"), row("456"), row("789"), ["-", "0", "."], ["left", "right", "delete", "done"]];

export const LABELS = { shift: "⇧", signs: "#é", left: "◀", right: "▶", space: "Space", delete: "⌫", done: "Done", enter: "⏎" };
export const NAMES = { shift: "Capitals", signs: "Signs and accents", left: "Cursor left", right: "Cursor right", delete: "Delete", enter: "New line" };

/// The rows of keys: digits for a number, else letters (capitals with
/// `shift`) or signs; a text of several lines gets a new-line key.
export function rows({ number = false, shift = false, signs = false, lines = false }) {
  if (number) return DIGITS;
  const keys = (signs ? SIGNS : LETTERS).map((r) => (shift ? r.map((k) => (k.length === 1 && k !== "ß" ? k.toUpperCase() : k)) : r));
  if (lines) keys[5] = [...FOOT.slice(0, -1), "enter", "done"];
  return keys;
}

/// `{ text, at }` (the cursor's place) after `key`: a character (or a
/// longer piece, pasted), "space", "enter", "delete", "left" or "right".
export function press({ text, at }, key) {
  if (key === "left") return { text, at: Math.max(0, at - 1) };
  if (key === "right") return { text, at: Math.min(text.length, at + 1) };
  if (key === "delete") return at ? { text: text.slice(0, at - 1) + text.slice(at), at: at - 1 } : { text, at };
  const add = { space: " ", enter: "\n" }[key] ?? key;
  return { text: text.slice(0, at) + add + text.slice(at), at: at + add.length };
}

// The start screen (index.html): it stays over the window until the
// library has come the first time (App's first load), then fades and goes.
export function started() {
  const s = document.getElementById("starting");
  if (!s || s.classList.contains("gone")) return;
  s.classList.add("gone");
  s.addEventListener("transitionend", () => s.remove(), { once: true });
  // Without a transition (reduced motion) there is no transitionend.
  setTimeout(() => s.remove(), 400);
}

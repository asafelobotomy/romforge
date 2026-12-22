// The pad bar's items for what has the focus: [button, what it does].
// Pure, so it is tested in Node.

// `kind`: what has the focus ("row", "heading", "text", "select",
// "range", "check", "video", "page", "scroll", "button" or null);
// `overlay`: "keyboard" or "box" for those that take the buttons
// themselves; `scope`: "app", "dialog" or "menu"; `tabs`: the shoulders
// turn tabs; `library`: the library is on screen; `picking`: several games
// are being picked; `fold`: the row has versions; `play`: it can start.
export function hints({ kind = null, overlay = null, scope = "app", tabs = false, library = false, picking = false, fold = false, play = false, sidebar = false }) {
  if (overlay === "keyboard") return [["accept", "Type"], ["west", "Delete"], ["north", "Space"], ["page", "Move the cursor"], ["context", "Capitals"], ["menu", "Done"], ["back", "Cancel"]];
  if (overlay === "box") return [["move", "Move"], ["page", "Width"], ["triggers", "Height"], ["accept", "Mark it"], ["back", "Cancel"]];
  const out = [];
  if (kind === "row") {
    out.push(["accept", play ? "Play" : "Details"], ["north", picking ? "Pick or drop" : "Pick several"]);
    if (fold) out.push(["west", "Versions"]);
    if (library) out.push(["triggers", "Letter"]);
  } else if (kind === "heading") out.push(["accept", "Open or close"]);
  else if (kind === "text") out.push(["accept", "Type"]);
  else if (kind === "range") out.push(["side", "Adjust"]);
  else if (kind === "check") out.push(["accept", "Tick"]);
  else if (kind === "video") out.push(["accept", "Play or pause"]);
  else if (kind === "page") out.push(["accept", "Mark a part"], ["page", "Turn the page"]);
  else if (kind && kind !== "scroll") out.push(["accept", "Choose"]);
  if (tabs) out.push(["page", "Tabs"]);
  else if (scope === "app" && library && kind !== "page") out.push(["page", "Platform"]);
  if (kind && kind !== "range" && kind !== "page") out.push(["stick", "Scroll"]);
  if (scope !== "app") out.push(["back", "Close"]);
  else {
    if (picking && kind === "row") out.push(["back", "Pick one"]);
    else if (!sidebar) out.push(["back", kind === "row" || !library ? "Sidebar" : "Games"]);
    out.push(["menu", "Settings"], ["context", kind === "row" ? "Game's menu" : "Emulators"]);
  }
  return out;
}

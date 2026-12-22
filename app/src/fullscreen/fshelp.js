// The help bar's items for what is on screen: [key or action, what it
// does]. Pure, so it is tested in Node.

// `keyboard` is the search's ("uq" while uQ's on-screen keyboard is up,
// whose buttons uQ maps), `searchOn` where its focus is; `playing` a game
// running from the mode; `keys` the bar names keys, not a pad's buttons
// (the search types from a keyboard, so its keys do other things).
export function helpBar({ menu, screen, buttons = [], button = 0, quitChord = "", boxOpen, focus, layout, fav, keyboard, searchOn, playing, keys = false }) {
  const quit = quitChord ? [[quitChord, "Held: quits a game"]] : [];
  if (menu) return [["move", "Move"], ["accept", "Choose"], ["back", "Close"]];
  if (playing) return [["accept", "Stop the game"], ["north", "Frame generation"], ...quit];
  if (screen === "search" && searchOn === "results") return [["move", "Move"], ["accept", "Open"], ["back", "Keyboard"]];
  if (screen === "search" && keys && (searchOn === "typed" || keyboard === "uq")) return [["accept", "Results"], ["Backspace", "Delete"], ["back", "Close"]];
  if (screen === "search" && keys) return [["move", "Move"], ["accept", "Type"], ["Backspace", "Delete"], ["back", "Close"]];
  if (screen === "search" && keyboard === "uq") return [["move", "Keys"], ["accept", "Type"], ["west", "Delete"], ["north", "Space"], ["menu", "Results"], ["back", "Close keyboard"]];
  if (screen === "search") return [["move", "Move"], ["accept", "Type"], ["north", "Space"], ["back", "Delete"], ["menu", "Results"]];
  if (screen === "game") {
    return [["accept", buttons[button]?.label ?? "Choose"], ["side", "Game"], ["west", "Favourite"], ["north", "Options"], ["back", "Back"], ...quit];
  }
  if (boxOpen) return [["side", "Turn"], ["accept", "Game"], ["north", "Options"], ["back", "Back"]];
  if (focus === "carousel") return [["side", "Platform"], ["accept", "Games"], ["back", "Desktop"], ["menu", "Menu"]];
  return [["accept", layout === "bookshelf" ? "Take out" : "Open"], ["west", fav ? "Unfavourite" : "Favourite"], ["north", "Options"], ["context", "More"], ...(layout === "shelves" || layout === "bookshelf" ? [] : [["jump", "Letter"]]), ["back", "Platforms"], ["menu", "Menu"]];
}

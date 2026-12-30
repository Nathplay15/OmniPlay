# Big Picture quick search and motion

## Controller quick search

Quick search finds games, smart collections, stores and settings from one
overlay. It works in Big Picture and desktop mode, with a controller, touch,
mouse or a physical keyboard.

| Input | Action |
| --- | --- |
| Right stick click (R3) | Open or close quick search |
| Ctrl+K or Ctrl+F | Open or close quick search |
| Header keyboard button (next to the search field) | Open quick search (touch and mouse) |
| `/` | Focus the header search field (unchanged) |
| D-pad or left stick | Move between keys, results, the letter bar and recent searches |
| A | Press the highlighted key, or open the highlighted result |
| B or Esc | Close quick search |
| X | Backspace |
| Y | Space |
| LB / RB | Switch between recent searches, the letter bar, the keyboard and the results |
| LT / RT (Page Up / Page Down) | Letter jump: browse the library alphabetically from the previous or next letter |
| Menu (Start) | Open the first result |

Y keeps its mapped action (game settings by default), and the View + Menu
Quick Menu combo keeps working while quick search is open.

Typing uses the same layout as the built-in on-screen keyboard. Results update
on every key press and are grouped as Games, Collections, Stores and Settings.
Choosing a game opens its details page in the library, a collection opens that
collection, a store filters the library to that store, and a setting opens
Settings on the matching category with the matching control focused.

Recent searches (up to 8) are stored locally in `localStorage` under
`omniplay-quick-search-recent` and appear when the query is empty. Clear
removes them.

When the query is empty, the results list shows the library in alphabetical
order, which is what letter jump navigates.

## Motion

- Focus moves in the library update the existing tiles instead of rebuilding
  the grid. CSS transitions on the focused tile therefore continue instead of
  restarting, and the grid is not laid out again on every move.
- The focused tile scales up with `transform`. The glow is a static shadow
  that is painted only when focus changes.
- The focused tile is scrolled into view with a short eased scroll.
- Library tab and filter changes, panels, dialogs, the on-screen keyboard and
  the Quick Menu animate with `transform` and `opacity` only.
- Animations are disabled when the system requests reduced motion
  (`prefers-reduced-motion`) and when Settings > Appearance > Animations is
  turned off.

## Fix: handheld and on-screen keyboard styles

`ui/style.css` had a missing closing brace after the disabled Play button
rule. Because of CSS nesting, every rule after it, including the handheld
layout, the on-screen keyboard and the Quick Menu styles, only applied inside
disabled Play buttons. The brace is restored, so those styles apply again.

## Measurement

Headless Chrome at 1280x800, demo library inflated to 240 games, 40 focus
moves. The cost of one focus move (JavaScript plus synchronous layout):

| View | Before | After |
| --- | --- | --- |
| Library grid | about 143-156 ms | about 22-28 ms |
| Home shelves | about 21-44 ms | about 12-15 ms |

Layout time over the 40 grid moves dropped from about 1.8-2.1 s to about
0.2-0.3 s. Frame pacing was not reliable on the test machine because other
builds were running at the same time (load average above 20 on 8 cores), and
the box has no GPU, so 60 fps on a ROG Ally X still needs a hardware check.

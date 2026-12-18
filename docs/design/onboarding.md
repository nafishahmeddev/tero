# First run: the Preview layout

The steps, words and rules are unchanged (docs/research/onboarding.md).
This page covers only how the steps look.

## Why v2 (A, B, C) fell short

1. **The form came first.** The welcome was a card holding three lines
   of text, so nothing showed what Tero is before it asked for a
   password.
2. **There was no picture.** The logo at tile size was the only image,
   and the outlines behind the card were decoration that meant nothing.
3. **The hierarchy was weak.** Step titles were 20 pt, the same as a
   dialog's, so first run read like a settings sheet rather than a
   welcome.
4. **The space had no purpose.** On a large window the content was a
   small block in an empty field, with nothing using the room.
5. **The rhythm was flat.** Track, title, fields and notice were all
   one gap apart, so nothing grouped.
6. **Progress competed with the title.** The step track sat inside the
   card, at the same weight as the content.
7. **Buttons fought each other.** A full-width button on the welcome
   and a small one at the far right on the steps gave two answers to
   the same question.

## What v3 does instead

- **A real picture for each step**, drawn from Tero's own parts
  (`components::firstrun::scene`):
  - the welcome shows three session cards on three hosts, the front one
    at a live prompt;
  - the safe is a card holding a lock, with the name being typed;
  - the hosts found appear as a ticked list;
  - Look shows Night and Day terminals side by side;
  - Ready shows the session connected, with a tick.
- **Display type:**
  - 30 pt for the welcome and the finish;
  - 26 pt for each step;
  - one supporting line;
  - 8 pt from a title to its line and 24 pt between sections, on the
    4 px grid.
- **Progress sits outside the content:** short pills, a slim rail, or a
  mono crumb line, depending on the direction.
- **One button answer everywhere:**
  - the welcome and the finish have one large button;
  - each step has Back at the left and the main button at the right,
    under the last field.
- **Flat surfaces:** tokens only, Night and Day, and every size from
  720 × 520 up.

## The layout (chosen 2026-12-18 from four directions)

The step's form is at the left, in a 440 px column centred in its half
and scrolling when the window is short. At the right, on a panel, is a
picture of what the step makes, drawn from what was typed: the safe
shows its name, and the hosts list shows the hosts found (or the folder
searched, when none were). A locked safe uses the same layout
(`firstrun::split`), with the safe's picture.

Parts: `components::firstrun` (`Step`, `screen`, `split`, `head`) and
`firstrun::scene` (the pictures). The other three directions, Showcase,
Sapphire and Terminal, were removed with their tokens and styles.

### Rules for the pictures

- They show Tero's own parts, true to how they look in the app: session
  cards with a real prompt, host rows, the lock. No decoration, no
  shapes that mean nothing, no gradients, glows or shadows.
- Outlines are one hairline; colours come from the theme only.
- Words in a picture are short and plain, and every word is true.

## Motion (to build after the choice; flat, and off under Reduce Motion)

- **Between steps:** the outgoing step fades out (120 ms) as the
  incoming one rises 8 px and fades in (180 ms, ease-out).
- **Scenes:**
  - the cursor blinks at 1 Hz;
  - on the welcome, the front card's last line types in once;
  - on the safe, the name on the picture follows the field as it is
    typed;
  - on Ready, the tick scales from 0.8 to 1 (160 ms).
- **Progress:** the pill or rail mark fills over 200 ms.

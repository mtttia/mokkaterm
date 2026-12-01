---
name: MokkaTerm
description: A terminal with nothing to hide, drawn like an engineer's sheet in coffee and cream.
colors:
  crema: "#e39b45"
  crema-light: "#efb56d"
  espresso: "#2b1a12"
  facet: "#4a2f22"
  roast: "#1d120c"
  cream: "#f6ead2"
  cream-dim: "#cdb995"
  code-comment: "#a08c70"
typography:
  display:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(2.75rem, 1.2rem + 5.6vw, 5.75rem)"
    fontWeight: 850
    lineHeight: 0.93
    letterSpacing: "-0.035em"
  headline:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(2.25rem, 1.5rem + 3.6vw, 4.25rem)"
    fontWeight: 850
    lineHeight: 0.98
    letterSpacing: "-0.03em"
  title:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(1.75rem, 1.4rem + 1.7vw, 2.75rem)"
    fontWeight: 850
    lineHeight: 1.02
    letterSpacing: "-0.03em"
  lede:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(1.25rem, 1.1rem + 0.7vw, 1.625rem)"
    fontWeight: 500
    lineHeight: 1.4
  body:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(1rem, 0.96rem + 0.2vw, 1.125rem)"
    fontWeight: 450
    lineHeight: 1.55
  label:
    fontFamily: "Archivo Narrow, Archivo, system-ui, sans-serif"
    fontSize: "1.05rem"
    fontWeight: 700
    letterSpacing: "0.06em"
  code:
    fontFamily: "JetBrains Mono, ui-monospace, monospace"
    fontSize: "0.9rem"
    lineHeight: 1.6
rounded:
  none: "0"
  full: "50%"
spacing:
  gutter: "clamp(1rem, 4vw, 3.5rem)"
  section: "clamp(4rem, 9vw, 8rem)"
  row: "0.8rem"
components:
  button-primary:
    backgroundColor: "{colors.espresso}"
    textColor: "{colors.crema}"
    rounded: "{rounded.none}"
    padding: "1rem 1.5rem"
  button-primary-hover:
    backgroundColor: "transparent"
    textColor: "{colors.espresso}"
  button-on-dark:
    backgroundColor: "{colors.crema}"
    textColor: "{colors.espresso}"
    rounded: "{rounded.none}"
    padding: "1rem 1.5rem"
  command-block:
    backgroundColor: "{colors.roast}"
    textColor: "{colors.cream}"
    padding: "0.8rem 1rem"
  copy-button:
    backgroundColor: "{colors.crema}"
    textColor: "{colors.espresso}"
    padding: "0 1rem"
  step-key:
    backgroundColor: "transparent"
    textColor: "{colors.espresso}"
    rounded: "{rounded.full}"
    size: "2rem"
  step-key-active:
    backgroundColor: "{colors.espresso}"
    textColor: "{colors.crema}"
    rounded: "{rounded.full}"
---

# Design System: MokkaTerm

## Overview

**Creative North Star: "The Drawing Sheet"**

The landing page is a technical drawing of a moka pot, the product's own logo, taken apart so each part names a feature. The page is a sheet of crema-coloured paper ruled in espresso: a framed border, a title block under the hero, numbered callouts, hairline schedules. Nothing is hidden, which is the product's own claim, so the structure (borders, rows, keys) is drawn in plain sight rather than softened away.

Density is calm and generous: very large, tight, heavy Archivo headlines against wide quiet ground, with long steps that each hold one idea beside a sticky drawing. The terminal's own screenshots are the only imagery besides the pot. The mood is warm, precise and unhurried; the identity lives in colour and line, not in decoration.

The docs (Starlight, `docs.css`) are the Read-mode companion: the same espresso, facet, cream and crema, remapped onto Starlight's gray and accent ramps in both a dark and a light theme, with Archivo and JetBrains Mono and 800-weight headings. Reading comfort leads there; the sheet framing does not carry over.

**Key Characteristics:**
- Two grounds only: crema (light, the hero and the drawing) and espresso (dark, the specification and footer), switched by one `.dark` scope that remaps `--ground`, `--ink` and `--ink-soft`.
- Ink-ruled structure: 2px espresso borders for frames and blocks, 1px for inner dividers.
- Square everything; the only round shapes are the numbered callout keys.
- Flat. No shadows, no gradients, no blur.
- Weight 850 Archivo at tight tracking for every heading; Archivo Narrow uppercase for labels.

## Colors

A coffee-and-cream palette taken from the logo: one warm amber ground, one near-black brown ink, and a cream that only appears on dark.

### Primary
- **Crema Amber** (#e39b45): the light-mode ground of the whole page, the button face on dark, the dark-mode accent for definition terms and code keys, and the selection and theme-color value.
- **Crema Light** (#efb56d): the hover face of the Copy button, and nothing else.

### Neutral
- **Espresso** (#2b1a12): ink on crema, every border and rule, the primary button, and the dark ground.
- **Facet Brown** (#4a2f22): secondary ink on crema (ledes, captions, body of steps) and the scrollbar thumb.
- **Roast** (#1d120c): the screenshot well, code blocks and command blocks; the deepest surface.
- **Cream** (#f6ead2): ink on dark and text inside code blocks.
- **Cream Dim** (#cdb995): secondary ink on dark and hairline rules in dark sections.
- **Code Comment** (#a08c70): comment colour inside the TOML sample only.

### Named Rules
**The Two-Grounds Rule.** A section is either crema with espresso ink or espresso with cream ink. Never a third ground, never a tint between them.

**The Ink Rule.** All lines, borders and text derive from the current `--ink`; rules are drawn in ink, not in a separate grey.

**The Inversion Rule.** On hover the filled button empties to a transparent face with ink text and its own border; fills and outlines trade places instead of the colour shifting.

## Typography

**Display Font:** Archivo (variable 100-900, with system-ui)
**Body Font:** Archivo
**Label Font:** Archivo Narrow (400-700), for uppercase labels and numerals
**Mono Font:** JetBrains Mono (with ui-monospace), slashed zero on

**Character:** A wide, heavy grotesque for statements, a condensed cousin for the drawing's annotations, and a mono for what the user types. Headlines are compressed by tracking and line height until they read as a block.

### Hierarchy
- **Display** (850, clamp 2.75rem to 5.75rem, 0.93): the hero h1 only, max 9.5em.
- **Headline** (850, clamp 2.25rem to 4.25rem, 0.98): section h2s (anatomy, specification, install).
- **Title** (850, clamp 1.75rem to 2.75rem, 1.02): each step's h3, max 14em.
- **Lede** (500, clamp 1.25rem to 1.625rem, 1.4): the sentence under a headline, 26 to 38ch, in Facet Brown.
- **Body** (450, clamp 1rem to 1.125rem, 1.55): running text, 52ch in steps.
- **Label** (Archivo Narrow 700, 0.72 to 1.05rem, 0.06 to 0.1em, uppercase): nav, title block, definition terms, figure captions, Copy button.
- **Code** (JetBrains Mono, 0.88 to 0.9rem, 1.6): inline code, TOML sample, command block.

### Named Rules
**The Heavy-and-Tight Rule.** Headings are 850 with negative tracking (-0.02em to -0.035em) and `text-wrap: balance`; never a light or regular heading.

**The Narrow-For-Annotation Rule.** Archivo Narrow uppercase is for navigation, schedules and captions, the vocabulary of a drawing sheet, not for decorative tags above headings.

## Layout

A single fluid gutter (`clamp(1rem, 4vw, 3.5rem)`) pads every section; sections are separated by `clamp(4rem, 9vw, 8rem)`. Two-column grids split 5/7 (hero, anatomy, install) or 7/5 (specification), with `clamp` gaps up to 6rem. The anatomy section pairs a sticky full-height drawing on the left with tall steps (min 92svh) scrolling past it; the active step lights its part of the drawing and fills its numbered key. Row rhythm in schedules is 0.8rem vertical padding with a hairline between rows.

The hero is a framed sheet filling the viewport (margin 0.5 to 0.9rem, 2px border) with nav, body and title block as three grid rows. Below 900px every grid collapses to one column, the wide drawing swaps for a tall narrow one inside the copy flow, the sticky stage becomes a 36svh strip pinned above the steps, the title block drops to two columns, and below 640px the in-page nav links hide. Content is readable without JavaScript; the observer only enhances.

## Elevation & Depth

Flat. Depth comes from ruled borders and from surface change: the dark Roast well for screenshots and code against the crema or espresso ground, and the swap between the two grounds. There are no shadows. State is shown by inversion, a 1px press translate, and a 3px currentColor focus outline offset by 3px.

### Named Rules
**The Flat-Sheet Rule.** No box-shadow, no gradient, no blur anywhere on the landing. A thing is raised only by a 2px border or a darker well.

## Shapes

Square corners throughout (radius 0); frames, buttons, figures, code and command blocks all have hard 2px ink borders. The one curve is the 2rem circle of the step key, a drawing callout bubble. The moka illustration is line art stroked in `--ink` and filled in `--ground`, so it re-inks itself on either ground. Docs images keep a 6px radius with a 1px border, a Read-mode concession.

## Components

### Buttons
- **Shape:** square, 2px border in its own colour.
- **Primary:** Espresso fill, Crema text, 800 weight 1.1rem, padding 1rem 1.5rem, leading download glyph in a square-capped 2.5px stroke SVG.
- **Hover / Focus:** inverts to transparent fill with Espresso text over 0.2s on the expo-out curve; active presses 1px down. On dark grounds the same button is Crema fill with Espresso text (on-dark).
- **Text link:** weight 800, underlined, offset 0.2em, 1.5px thickness.

### Callout key
A 2rem circle with a 2px ink border and the step number inside. When its step is active it fills with ink, takes ground-coloured text and scales to 1.12 over 0.4s.

### Figures (screenshots)
2px ink border on a Roast well, with a Narrow uppercase caption bar on the ground colour closed by a 2px rule.

### Command block
Roast background, Cream mono text, 2px ink border, with a Copy button on the right edge (Crema fill, Narrow uppercase, 2px left rule, Crema Light on hover) that reads Copied or Select it for 1.8s.

### Schedules (title block, spec list, install steps)
Definition lists and ordered lists drawn as ruled rows: title block in four columns with 1px inner dividers under a 2px rule; spec list in a 9rem term column over a 2fr value with tabular numerals; install steps with a 2.2rem Narrow numeral in a 3.2rem column between 2px rules. On dark, terms take Crema and values Cream.

### Navigation
A single ruled bar inside the sheet: wordmark with the pot icon at left (800), uppercase Narrow links at right with a 2px underline that appears on hover.

### Signature: The Anatomy Drawing
A line-art moka pot split into six parts (aroma, lid, chamber, filter, boiler, handle), exploded once on load in the hero with labelled callouts, then used as the sticky stage. The active part is fully inked; inactive parts fade by opacity (0.45s) and shift by translate (0.6s). Motion runs only under `prefers-reduced-motion: no-preference`.

## Do's and Don'ts

### Do:
- **Do** draw structure with 2px ink borders and 1px hairlines, in the current `--ink`.
- **Do** keep every heading at weight 850 with negative tracking.
- **Do** use `--ground`, `--ink` and `--ink-soft` so a section can flip to the dark ground by adding `.dark`.
- **Do** mark states by inversion (fill to outline), not by colour change or shadow.
- **Do** keep content visible without motion or JavaScript.
- **Do** label what is not built as "Not yet", in plain words.

### Don't:
- **Don't** add shadows, gradients, blur or rounded cards.
- **Don't** introduce a third ground or an accent hue beyond the logo's amber.
- **Don't** put Facet Brown ink on the dark ground or Cream Dim ink on crema; each ground has its own ink-soft.
- **Don't** use Archivo Narrow at body size or for headings.
- **Don't** invent social proof, counts or benchmarks; use the real screenshots and the specification.

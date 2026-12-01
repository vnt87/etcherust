---
version: 1
slug: "site-src-pages-index-astro"
primary_target: "site/src/pages/index.astro"
related_targets: []
---

# Surface brief: landing page (site/src/pages/index.astro)

Scope: the public landing page of Etcherust, at the site root. Visitor mode: Persuade.

Audience: hobbyists and makers, IT staff, developers, and scripts or agents (see PRODUCT.md).
Job: decide to download Etcherust for Windows, or go read the docs.
Action: two equal calls to action in the first viewport: Download for Windows, and Read the docs.
Proof and content: real captures of the app (docs/images), the real write and bad-block results from the
README, and the facts in PRODUCT.md. No invented numbers, users, testimonials or comparisons.
Constraints: no third-party scripts, fonts or embeds; no tracking; motion respects prefers-reduced-motion;
the page works without JavaScript for its content.

Chosen direction: THE ROLL, lead card: Instrument bench.
Memorable moment: the first screen is a bench of instruments (a drive gauge, a verify meter, a bad-block grid)
reading real values, so the safety claim is shown before it is stated.
Unresolved: the exact palette hex values (set in DESIGN.md at finish); the download link target (the release
zip, to be published).

## Direction contract

THESIS: A flasher's landing page that shows its checks as instruments: the drive, the verify, the block map.
It refuses the category default of a hero photo of a USB stick and a generic download button.

OWN-WORLD: Machined dark steel panels taken from the logo's brushed gear, one cyan etch glow for live readings,
one copper accent reserved for warnings and refusals. Gauge faces, bar meters and a block grid in tabular
monospace numerals. Hairline rules, no cards with shadows.

STORY: The visitor reads the instruments and understands that Etcherust checks the drive before and after the
write. They believe it because the readings are the app's own (the 4 GB stick, 983,296 blocks, 0 bad). They
act: download, or read the guide.

FIRST VIEWPORT: Top bar with the logo at left and two links (Download, Docs) at right. Below, the instrument
bench spans the width: three instruments side by side (drive, verify, block map), each reading a real value,
animating once to its reading on load. Under the bench, one line of copy: "Write an image. Check it. Know the
drive." Two equal buttons below the line: Download for Windows (primary) and Read the docs (secondary).

FORM: Instrument bench. Position on the ordered list: first (the roll led with it). SEED REFERENCE
seed: 855118c38828c3a0 (from the persuade concept seed).

Sections after the first viewport follow one instrument each: refusal (drives the app will not write to),
verify (the read-back), bad blocks (the block map at full size), CLI (the same engine, scripts and agents), and a
closing download row. Motion is one orchestrated settle per section on scroll; reduced motion shows the readings.

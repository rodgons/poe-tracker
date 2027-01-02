# GGG's art only in the Main window, and only from GGG's server

The app follows Path of Exile's colours so it reads as part of that world, but it isn't GGG's and mustn't pass for it. GGG's art, textures and logos are never bundled or redrawn. The owner approved three exceptions, all in the Main window: gem pictures (2026-11-24), the passive tree's sprite sheets (2026-12-02), and item pictures with the Ascendancy's portrait (2026-12-09). They load from GGG's image server when first drawn and are kept in the OS cache folder. We ship only tables of where each picture is (`app/assets/*.json`).

The in-game panels use none of it.

## Consequences

- Every picture needs something to show without it: the plain Mini-tree, a drawn glyph, the class's start art.
- States are never told apart by art or hue alone: numbers, outlines, crosses and labels carry them (PRODUCT.md, Accessibility).

# `me bundle` {#me-bundle}

Validate a wallet backup's public strings and emit a plate manifest and checklist. The strings are public; the CLI refuses secret ones.

In the subcommand selector the form is titled **Bundle (plate manifest and previews)**.

> **GUI form:** see [GUI Forms › me › bundle](#gui-form-me-bundle).

## Outline {#me-bundle-outline}

- [`--in`](#me-bundle-in) — Read newline-separated public strings from this file instead of stdin
- [`--manifest`](#me-bundle-manifest) — Write the manifest JSON to this file instead of stdout
- [`--png`](#me-bundle-png) — With --preview, render PNG instead of SVG
- [`--preview`](#me-bundle-preview) — Render each public plate to an image in this directory via the `me-preview` sidecar

## `--in` {#me-bundle-in}

Path field with a **Browse…** button (an open-file dialog). Read newline-separated public strings from this file instead of stdin.

## `--manifest` {#me-bundle-manifest}

Path field with a **Browse…** button (a save-file dialog). Write the manifest JSON to this file instead of stdout.

## `--png` {#me-bundle-png}

Checkbox. With --preview, render PNG instead of SVG.

## `--preview` {#me-bundle-preview}

Path field with a **Browse…** button (a folder dialog). Render each public plate to an image in this directory via the `me-preview` sidecar. The sidecar is discovered only alongside the `me` executable (release archives ship them together) — `$PATH` is not searched. For a non-standard install, point at it explicitly with `ME_PREVIEW_BIN=/path/to/me-preview`. If no sidecar is found, previews are skipped (a note is printed) and the manifest is still emitted. The window waits while this runs.

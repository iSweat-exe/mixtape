---
name: mixtape-brand
description: >
  How to use the Mixtape brand: logo, colours, type, interface icons, app icons,
  README and Discord images. Use before adding or changing anything people see
  that carries the brand: an icon or the logo in the application, app icons, the
  README and other GitHub pages, release notes, Discord images, a website, a
  social image, or a new asset in the same style.
---

# Mixtape brand

The brand kit is `assets/brand`. Every file is an SVG with outlined text. Look there first: most needs already have a file. Use the file as it is. Do not redraw it, trace it or paste its paths into code.

`assets/brand/README.md` shows every asset with its name.

## Pick a file

| You need | Use |
|---|---|
| The logo on a dark background | `logo/*/*-color-on-dark.svg` |
| The logo on a light background | `logo/*/*-color-on-light.svg` |
| The logo in one colour | `logo/*/*-black.svg` or `*-white.svg` |
| The cassette at 17 to 48 px | `logo/symbol/mixtape-symbol-small.svg` |
| The cassette at 16 px or less | `logo/symbol/mixtape-symbol-16px.svg` |
| An icon in the application | `ui-icons/black/`, through the `Icon` component |
| An icon in a Markdown title | `github/section-icons/` |
| The top of a README | `github/animated/hero-dark.svg` and `hero-light.svg` |
| The top of another document | `github/doc-headers/` |
| A button, a status, a feature | `github/buttons/`, `github/pills/`, `github/cards/` |
| A link preview | `social/og-image.svg`, or `github/banners/social-preview.svg` for the repository |
| A profile picture | `social/avatar.svg` |
| Anything on Discord | `discord/`, exported to PNG |
| A background | `backgrounds/desktop/`, `backgrounds/phone/`, `backgrounds/tiles/` |

The logo comes in four forms: `symbol` is the cassette, `wordmark` is the name, `horizontal` and `stacked` are both. Use `horizontal` unless the space is square.

`github/banners/screenshot.svg` is a placeholder. Never publish it.

## Colours

The values are in `colors/colors.css` and `colors/tokens.json`.

| Name | Value | Use |
|---|---|---|
| Tape Lime | `#C9EC4B` | The brand colour: large areas, the cassette, the main button |
| Deck Black | `#121110` | Dark backgrounds, and text on lime, cream and red |
| Label Cream | `#FFF6E8` | Text on black, light backgrounds |
| Rewind Red | `#E4573D` | A second colour, in small amounts |
| Lime Ink | `#4F6100` | Lime text on a light background |
| Surface 1, Surface 2 | `#1D1B18`, `#2A2723` | Cards on black |
| Line | `#4A443B` | Borders on black |
| Muted on dark, Muted on light | `#B3A999`, `#665C4E` | Secondary text |

Contrast decides which pairs may carry text. Small text needs 4.5.

| Pair | Contrast | Text |
|---|---|---|
| Cream on black, black on cream | 17.6 | Yes |
| Black on lime, lime on black | 14.0 | Yes |
| Lime Ink on cream | 6.4 | Yes |
| Black on red, red on black | 5.1 | Yes |
| Cream on red, red on cream | 3.4 | Large titles only |
| White on lime, lime on cream | 1.3 | Never |

## Type and words

- Titles: Inter Display ExtraBold. Everything else: Inter. The application bundles Inter 400 to 700 in `assets/fonts`, not Inter Display.
- The name is "Mixtape", with a capital M. Lowercase is for code: the `mixtape` binary, folders, `mixtape://` links.
- The tagline is "Your music, on every device."

## Logo rules

- Keep the tilt, the proportions and the colours. No outline, shadow, gradient or effect.
- The cassette is lime, black or white. It never takes the accent of a theme or of a cover.
- On a photo or a busy cover, use the one-colour logo that reads best, or put `color-on-light`, which has its own black tile.
- Do not put the logo next to a service's logo in a way that suggests a partnership.

## In the application

Interface icons go through `crates/app-tauri/ui/src/ui/Icon.tsx`, which paints the black file with the current text colour. To use one more icon of the kit:

1. Import `assets/brand/ui-icons/black/<name>.svg` in `Icon.tsx`.
2. Add it to `ICONS`. If the kit has `<name>-fill.svg`, add it as `<name>Fill`: `<Icon name="…" filled />` then finds it. The filled version means "active".

Do not inline an SVG in a component, and do not add an icon library. `ui-icons/white` is for pages that cannot recolour a file, such as Markdown.

The logo goes through `crates/app-tauri/ui/src/components/Brand.tsx`: `Brand` for the cassette with the name, `Mark` for a large cassette. Both take the colour of the text (`--text`): in the application the logo has one colour, never lime, so that it does not clash with an accent taken from a cover.

The accent of the Bobine themes is Tape Lime. Aurora has its own, and a cover can replace any of them, so never write a colour in a component:

- `--accent` fills: a main button, a switch. What is on it takes `--on-accent`.
- `--accent-ink` is for text, icons, borders and sliders. It is Lime Ink in the light theme, where lime cannot be read.

Icons of music services are in `assets/icons`. They belong to the services and are not part of the brand.

## App icons

Never edit the files of `crates/app-tauri/icons` by hand. `source.json` names their sources in the kit. After a change of the kit, from `crates/app-tauri`:

```sh
./ui/node_modules/.bin/tauri icon icons/source.json -o /tmp/icons
./ui/node_modules/.bin/tauri icon ../../assets/brand/app-icons/mixtape-macos.svg -o /tmp/icons-mac
```

Copy `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png` and `icon.ico` from the first folder, and `icon.icns` from the second: macOS icons have a margin the others do not. CI makes the Android and iOS icons from `source.json`.

`icons/android-foreground.svg` is the cassette with a wider margin, because Android crops the edges of adaptive icons. Tauri ignores `android_fg_scale` here, so the margin is in the file.

## On GitHub

Link the files with a relative path. GitHub shows SVG files, animations included.

An image that changes with the reader's theme:

```html
<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/github/animated/hero-light.svg">
  <img src="assets/brand/github/animated/hero-dark.svg" alt="Mixtape. Your music, on every device." width="100%">
</picture>
```

- Write in `alt` what the image says. Leave it empty for a decorative one.
- One hero per page. Buttons are 44 px high.
- Section icons go in `##` titles with `width="32" align="top"`. This centres them on the text. `align="center"` puts them 8 px too low on GitHub.
- An icon before a title changes its anchor: `## <img …> Install` is reached with `#-install`, not `#install`.
- A button that leads nowhere is worse than none. There is no Discord or website link yet, so `discord.svg` and `website.svg` wait.
- Check that a card is true before you use it. `cards/friends.svg` says friends see what each other listens to, which the application does not do outside a listening session.
- Shields.io badges: `labelColor=121110&color=C9EC4B`.

## Discord and other places that need a PNG

Discord refuses SVG files. For a square image, from `crates/app-tauri`:

```sh
./ui/node_modules/.bin/tauri icon ../../assets/brand/discord/emojis/mx_play.svg -p 128 -o /tmp/png
```

For any other shape, use the width and height written in the file. From `crates/app-tauri/ui`:

```sh
bunx playwright screenshot --viewport-size=1200,360 "file:///<repository>/assets/brand/discord/embed-banners/release.svg" /tmp/release.png
```

Emojis are 128 px, stickers 320 px, embed thumbnails 256 px. Do not commit the PNG files.

## Draw something new

Only when the kit has nothing close. Start from the nearest file and keep its rules:

- Interface icon: 24 px grid, `viewBox="0 0 24 24"`, stroke 2, round caps and joins, no colour but black. Make the filled version too if it can be active, and the white copy in `ui-icons/white`.
- Illustration: flat areas of the four main colours, thick shapes, large round corners. The cassette, its reels and the stripes of tape are the vocabulary. They lean 12 degrees, up to the right.
- No gradient, shadow, glow, 3D or thin outline.
- Outline the text. A viewer does not have the font.
- Add the file to the kit in the folder of its kind, with a lowercase name and hyphens, and to `assets/brand/README.md`.

## Before you finish

1. Look at the result, rendered, on a dark and on a light background, at the size it will have.
2. Check that no text is white on lime or lime on a light background.
3. Check that the logo comes from a file of the kit.
4. In the application, run `bun run --cwd crates/app-tauri/ui verify`.

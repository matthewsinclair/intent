---
id: IN-CO-STYLE-002
language: content
category: style
severity: warning
title: Every content image has meaningful alt text
summary: >
  Every image that carries meaning has descriptive alt text; decorative images
  declare themselves empty (`alt=""`). Alt text is what a screen-reader user, a
  reader on a broken connection, and the image-search index all receive in place
  of the picture.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
  - "**/*.html"
references: []
related_rules: []
status: active
---

# Every content image has meaningful alt text

An image that means something says what; an image that means nothing says so explicitly.

## Problem

An image with no alt text is invisible to a screen-reader user and to image search, and shows nothing but a broken-image icon when the asset fails to load. Worse is alt text that repeats the filename (`alt="IMG_2043.jpg"`) or the word "image". The reader must sit through that noise. Meaningful content deserves a meaningful description; a decorative flourish deserves an explicit empty alt so assistive tech skips it rather than announcing a filename.

## Detection

- Markdown `![](...)` or `![ ]` with an empty or whitespace-only alt is a candidate. Markdown has no other way to mark an image decorative, so a grep cannot tell a content image from a decorative one. Confirm that the image carries meaning before you report it.
- HTML `<img>` with no `alt` attribute is always a finding.
- Alt text that is a filename, an extension (`.jpg`, `.png`), or the literal word "image" / "photo".

## Bad

```markdown
![](/img/dashboard.png)

![IMG_2043.jpg](/img/team.jpg)
```

## Good

```markdown
![The analytics dashboard showing weekly active users trending up](/img/dashboard.png)

<!-- decorative divider: explicitly empty so screen readers skip it -->

![](/img/flourish.svg)
```

## When This Applies

- Every image that conveys information, on any indexable page.
- Especially diagrams, screenshots, and charts, where the alt text carries the content.
- Markdown image syntax, MDX `<Image>` and HTML `<img>`.

## When This Does Not Apply

- Decorative images correctly marked `alt=""`: empty is the right answer.
- CSS background images and icon fonts that carry no meaning.

## Further Reading

- IN-CO-STYLE-001: page meta, the sibling discoverability rule.

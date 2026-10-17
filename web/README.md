# web

Development copy of the browser tools: plain HTML, CSS and ES modules, no build step (ADR-008).
`mt-boot` embeds these files into the image; `manytalk serve --assets-dir web/` serves them from
disk while developing. The first tools (`<mt-transcript>`, `<mt-workspace>`) arrive with
milestone M1d.

# Files a Member might send

Small real files the tests hand the cleaner (spec #281), and the router tests of the later tickets send as uploads.
Each is described by what a test relies on; they were made once with Pillow, and the PNG over 50 megapixels by writing its chunks by hand.

| File | What it is |
|---|---|
| `sideways-with-gps.jpg` | A JPEG of 2000 by 1000 stored pixels, red on the left half and blue on the right, with EXIF orientation 6 (a quarter turn clockwise to show it, so upright it is 1000 by 2000, red on top) and a GPS position |
| `transparent.png` | A PNG of 2400 by 800: the left third fully transparent over black pixels, the middle third green, the right third blue |
| `transparent.webp` | The same picture as `transparent.png`, as a lossless WebP |
| `small.webp` | A WebP of 300 by 200, all yellow, smaller than 400 px on its longest side |
| `picture.gif` | A GIF of 16 by 16 |
| `picture.svg` | An SVG of 16 by 16 |
| `not-a-picture.jpg` | A text file named as a JPEG |
| `over-50-megapixels.png` | A PNG whose header claims 10000 by 5001 pixels (50,010,000) and whose data is a few bytes, so decoding it would fail: only its header can refuse it as too heavy |
| `deep-48-megapixels.png` | A PNG whose header claims 8000 by 6000 pixels of 16 bits a channel with transparency, 384 MB decoded, under 50 megapixels but over the decoder's allocation limit, with the same few bytes of data |

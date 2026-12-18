# The dev seed's sample pictures

The files `just seed` cleans, as an upload is cleaned, into the sample **Images** and **Avatar** of the local stack (spec #281, "Locally"; spec #333, "Locally").
`crates/api/src/images/seed.rs` says where each one goes; the cleaned JPEGs are never committed, only these.

They were drawn for this repository with Pillow, from plain shapes: no person, number plate or document appears in any of them.
They are part of the repository and under its licence, the AGPL (see `LICENSE`).

| File | What it shows | Where the seed puts it |
|---|---|---|
| `tall-bus-stop.jpg` | A bus stop's sign on its pole at dusk, 600 by 900, a JPEG | **Problem** 1, first, the tall one |
| `wide-road.png` | A bus on an empty road, 1200 by 500, a PNG | **Problem** 1, second, the wide one |
| `square-clock.webp` | A clock over a shelter's roof, 800 by 800, a WebP | **Problem** 1, third |
| `market-crates.png` | Crates of fruit at a market stall, 800 by 600, a PNG | The **Hidden** **Problem** 3 |
| `street-pothole.jpg` | A pothole under an unlit street lamp, 900 by 600, a JPEG | **Problem** 4, with a description |
| `map-on-phone.png` | A bus on a map, on a phone, 600 by 1000, a PNG | **Solution** 2, first, the tall one |
| `map-on-laptop.png` | Two buses on a map, in a browser, 1200 by 700, a PNG | **Solution** 2, second, the wide one, with a description |
| `avatar-sun.jpg` | A sun over a hill, 400 by 400, a JPEG | `vecina`'s **Avatar** |

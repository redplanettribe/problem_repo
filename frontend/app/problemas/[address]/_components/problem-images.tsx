/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import { largeImagePath, type ProblemImage } from "@/lib/api/images";

// A Problem's Images, whole, one under another at the column's width, in the order the API
// answers them, which is their upload order; a tall one is capped in height and centred, never
// cropped (globals.css). Each keeps its stored width and height, so the page does not jump as it
// loads, and links to its 1600 px file. With none, nothing takes their place.
export function ProblemImages({
  images,
  alt,
}: {
  images: ProblemImage[];
  /** The alt text of an Image whose poster gave no description. */
  alt: string;
}) {
  if (images.length === 0) return null;
  return (
    <div className="problem-images">
      {images.map((image) => {
        const path = largeImagePath(image.key);
        return (
          <a key={image.key} href={path}>
            <img
              src={path}
              alt={image.description ?? alt}
              width={image.width}
              height={image.height}
            />
          </a>
        );
      })}
    </div>
  );
}

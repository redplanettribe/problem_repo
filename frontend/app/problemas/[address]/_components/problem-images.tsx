/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import { largeImagePath, type ProblemImage } from "@/lib/api/images";

/**
 * What an Image says to whoever cannot see it: its poster's description, or `fallback`, which
 * names the Problem. The page and its link preview both take it, so the two never disagree.
 */
export function imageAlt(image: ProblemImage, fallback: string): string {
  return image.description ?? fallback;
}

// The API answers the Images in upload order, which the page keeps. Each keeps its stored width
// and height, so the page does not jump as it loads, and links to its 1600 px file for a closer
// look.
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
              alt={imageAlt(image, alt)}
              width={image.width}
              height={image.height}
            />
          </a>
        );
      })}
    </div>
  );
}

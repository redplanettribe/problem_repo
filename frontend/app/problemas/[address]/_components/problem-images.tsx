/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import Link from "next/link";
import { largeImagePath, type ProblemImage } from "@/lib/api/images";

/**
 * What an Image says to whoever cannot see it: its poster's description, or `fallback`, which
 * names the Problem. The page and its link preview both take it, so the two never disagree.
 */
export function imageAlt(image: ProblemImage, fallback: string): string {
  return image.description ?? fallback;
}

/** The line its poster reads under one Image: where it stands among them, and how to delete it. */
export type PosterLine = {
  /** "Foto 2 de 3", for the Image at `position` from 1. */
  position: (position: number) => string;
  /** "Eliminar esta foto". */
  remove: string;
  /** The page that confirms deleting the Image with this key. */
  removalPath: (key: string) => string;
};

// The API answers the Images in upload order, which the page keeps. Each keeps its stored width
// and height, so the page does not jump as it loads, and links to its 1600 px file for a closer
// look. Its poster reads one small line under each, Hidden or not, since deleting only takes
// content off the site; the link's place beside "Foto n de m" says which Image it deletes.
export function ProblemImages({
  images,
  alt,
  poster,
}: {
  images: ProblemImage[];
  /** The alt text of an Image whose poster gave no description. */
  alt: string;
  /** The line under each Image, for its poster alone; null for anyone else. */
  poster: PosterLine | null;
}) {
  if (images.length === 0) return null;
  return (
    <div className="problem-images">
      {images.map((image, index) => {
        const path = largeImagePath(image.key);
        return (
          <div key={image.key} className="problem-image">
            <a href={path}>
              <img
                src={path}
                alt={imageAlt(image, alt)}
                width={image.width}
                height={image.height}
              />
            </a>
            {poster && (
              <p className="problem-image-line">
                <span>{poster.position(index + 1)}</span>
                <Link href={poster.removalPath(image.key)}>
                  {poster.remove}
                </Link>
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}

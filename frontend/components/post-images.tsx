/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import Link from "next/link";
import { largeImagePath, type PostImage } from "@/lib/api/images";

/**
 * What an Image says to whoever cannot see it: its poster's description, or `fallback`, which
 * names the Problem or the Solution. The page, its link preview and the confirmation of deleting
 * it all take it, so they never disagree.
 */
export function imageAlt(image: PostImage, fallback: string): string {
  return image.description ?? fallback;
}

/**
 * The line its poster reads under one Image, its copy and addresses built by the page, which
 * holds the post and the translations, since a Problem says "foto" where a Solution says
 * "imagen"; a position counts from 1.
 */
export type PosterLine = {
  position: (position: number) => string;
  deleteLabel: string;
  deletionPath: (key: string) => string;
};

// The Images of a Problem or a Solution, shown whole, one under another. The API answers them in
// upload order, which the page keeps. Each keeps its stored width and height, so the page does not
// jump as it loads, and links to its 1600 px file for a closer look. Its poster reads one small
// line under each, Hidden or not, since deleting only takes content off the site; the link's place
// beside "Foto n de m" or "Imagen n de m" says which Image it deletes.
export function PostImages({
  images,
  alt,
  poster,
}: {
  images: PostImage[];
  /** The alt text of an Image whose poster gave no description, which names its post. */
  alt: string;
  /** The line under each Image, for its poster alone; null for anyone else. */
  poster: PosterLine | null;
}) {
  if (images.length === 0) return null;
  return (
    <div className="post-images">
      {images.map((image, index) => {
        const path = largeImagePath(image.key);
        return (
          <div key={image.key} className="post-image">
            <a href={path}>
              <img
                src={path}
                alt={imageAlt(image, alt)}
                width={image.width}
                height={image.height}
              />
            </a>
            {poster && (
              <p className="post-image-line">
                <span>{poster.position(index + 1)}</span>
                <Link href={poster.deletionPath(image.key)}>
                  {poster.deleteLabel}
                </Link>
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}

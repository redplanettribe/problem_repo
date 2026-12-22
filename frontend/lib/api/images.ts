import type { components, paths } from "../api-types";
import { problemPath } from "./problems";
import { solutionPath } from "./solutions";

/** An Image of a Problem or a Solution as its post's read carries it. */
export type PostImage = components["schemas"]["Image"];

/** Why the API refused an Image, as either form that adds one receives it. */
export type ImagePageError = components["schemas"]["ImagePageError"];

// An Image's 1600 px file. The browser itself fetches it, at a path of the site which Next
// forwards to the API (ADR 0003) with the browser's cookies, so the poster of a Hidden Problem or
// Solution sees its Images; typing it as a path of the contract makes a renamed route a type
// error.
const LARGE_IMAGE_PATH = "/api/v1/images/{key}/1600.jpg" satisfies keyof paths;

/** The address of an Image's 1600 px file, the one a post's page shows and links to. */
export function largeImagePath(key: string): string {
  return LARGE_IMAGE_PATH.replace("{key}", key);
}

/** Whether the poster may add one more Image to a post, and if not why, as its read says. */
export type ImageAdding = components["schemas"]["ImageAdding"];

/**
 * Whether a post's page offers its poster the way to add an Image: while it holds fewer than the
 * most it may, and never on a Hidden one, whose read says `hidden` or, for anyone else, nothing.
 * A cap leaves the link, and the form says why.
 */
export function offersImageAdding(post: {
  postedByMe: boolean;
  hidden: boolean;
  imageAdding: ImageAdding | null;
}): boolean {
  const refusal = post.imageAdding?.refusal;
  return (
    post.postedByMe &&
    !post.hidden &&
    post.imageAdding !== null &&
    refusal !== "three" &&
    refusal !== "hidden"
  );
}

/**
 * The most Images a Problem or a Solution holds: the API's `domain::images::IMAGES_PER_POST_MAX`.
 */
export const IMAGES_PER_POST_MAX = 3;

/**
 * The most characters an Image's description may have: the API's
 * `domain::images::DESCRIPTION_CHARS_MAX`. The description is one line, so a browser counts
 * it as the API does.
 */
export const IMAGE_DESCRIPTION_CHARS_MAX = 200;

// Where the form that adds an Image posts, a multipart body the browser itself sends, as it does
// the other forms of the site.
const ADD_IMAGE_PATH = "/api/v1/problems/{number}/images" satisfies keyof paths;

/** Where the form that adds an Image to the Problem with the public `number` posts. */
export function addImagePath(number: number): string {
  return ADD_IMAGE_PATH.replace("{number}", String(number));
}

/**
 * The address of the page where a Problem's poster adds an Image, which hangs from the address
 * of its page as the edit page does; the API sends a refused upload back to it, built from the
 * title as stored.
 */
export function imageFormPath(problem: {
  number: number;
  slug: string;
}): string {
  return `${problemPath(problem)}/foto`;
}

// An Image's 400 px file, the small version the page that confirms deleting it shows.
const SMALL_IMAGE_PATH = "/api/v1/images/{key}/400.jpg" satisfies keyof paths;

/** The address of an Image's 400 px file, the one the confirmation of deleting it shows. */
export function smallImagePath(key: string): string {
  return SMALL_IMAGE_PATH.replace("{key}", key);
}

// Where the confirmation page's "Sí, eliminar" posts, which the browser itself requests as it
// does the confirmation of removing a Problem.
const DELETE_IMAGE_PATH =
  "/api/v1/problems/{number}/images/{key}/delete" satisfies keyof paths;

/** Where "Sí, eliminar" posts to delete the Image `key` of the Problem with the public `number`. */
export function deleteImagePath(number: number, key: string): string {
  return DELETE_IMAGE_PATH.replace("{number}", String(number)).replace(
    "{key}",
    key,
  );
}

// An Image's key as the API makes it, never changed: 32 lowercase hexadecimal digits.
const IMAGE_KEY = /^[0-9a-f]{32}$/;

/** Whether `value` has the shape of an Image's key, so it may name one in an address. */
export function isImageKey(value: string): boolean {
  return IMAGE_KEY.test(value);
}

/**
 * The address of the page where a Problem's poster confirms deleting its Image `key`, which
 * hangs from the address of the form that adds one.
 */
export function imageDeletionPath(
  problem: { number: number; slug: string },
  key: string,
): string {
  return `${imageFormPath(problem)}/${key}/eliminar`;
}

// Where a Solution's form that adds an Image posts, and the confirmation of deleting one, which
// the API answers as it does a Problem's.
const ADD_SOLUTION_IMAGE_PATH =
  "/api/v1/solutions/{number}/images" satisfies keyof paths;
const DELETE_SOLUTION_IMAGE_PATH =
  "/api/v1/solutions/{number}/images/{key}/delete" satisfies keyof paths;

/** Where the form that adds an Image to the Solution with the public `number` posts. */
export function addSolutionImagePath(number: number): string {
  return ADD_SOLUTION_IMAGE_PATH.replace("{number}", String(number));
}

/**
 * Where "Sí, eliminar" posts to delete the Image `key` of the Solution with the public `number`.
 */
export function deleteSolutionImagePath(number: number, key: string): string {
  return DELETE_SOLUTION_IMAGE_PATH.replace("{number}", String(number)).replace(
    "{key}",
    key,
  );
}

/**
 * The address of the page where a Solution's poster adds an Image, which hangs from the address of
 * its page and says "imagen" where a Problem's says "foto"; the API sends a refused upload back to
 * it, built from the name as stored.
 */
export function solutionImageFormPath(solution: {
  number: number;
  slug: string;
}): string {
  return `${solutionPath(solution)}/imagen`;
}

/**
 * The address of the page where a Solution's poster confirms deleting its Image `key`, which
 * hangs from the address of the form that adds one.
 */
export function solutionImageDeletionPath(
  solution: { number: number; slug: string },
  key: string,
): string {
  return `${solutionImageFormPath(solution)}/${key}/eliminar`;
}

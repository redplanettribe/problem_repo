import type { components, paths } from "../api-types";
import { problemPath } from "./problems";

/** An Image of a Problem as its read carries it. */
export type ProblemImage = components["schemas"]["ProblemImage"];

// An Image's 1600 px file. The browser itself fetches it, at a path of the site which Next
// forwards to the API (ADR 0003) with the browser's cookies, so the poster of a Hidden Problem
// sees its Images; typing it as a path of the contract makes a renamed route a type error.
const LARGE_IMAGE_PATH = "/api/v1/images/{key}/1600.jpg" satisfies keyof paths;

/** The address of an Image's 1600 px file, the one a Problem's page shows and links to. */
export function largeImagePath(key: string): string {
  return LARGE_IMAGE_PATH.replace("{key}", key);
}

/** Whether the poster may add one more Image to a Problem, and if not why, as its read says. */
export type ImageAdding = components["schemas"]["ImageAdding"];

/** The most Images a Problem holds: the API's `domain::images::IMAGES_PER_PROBLEM_MAX`. */
export const IMAGES_PER_PROBLEM_MAX = 3;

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

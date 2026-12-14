import type { components, paths } from "../api-types";

/** An Image of a Problem as its read carries it: its key, its 1600 px size and its description. */
export type ProblemImage = components["schemas"]["ProblemImage"];

// An Image's 1600 px file. The browser itself fetches it, at a path of the site which Next
// forwards to the API (ADR 0003) with the browser's cookies, so the poster of a Hidden Problem
// sees its Images; typing it as a path of the contract makes a renamed route a type error.
const LARGE_IMAGE_PATH = "/api/v1/images/{key}/1600.jpg" satisfies keyof paths;

/** The address of an Image's 1600 px file, the one a Problem's page shows and links to. */
export function largeImagePath(key: string): string {
  return LARGE_IMAGE_PATH.replace("{key}", key);
}

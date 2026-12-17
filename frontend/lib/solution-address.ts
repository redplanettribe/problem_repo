import { notFound, permanentRedirect } from "next/navigation";
import { cache } from "react";
import { readSolution, type Solution, solutionPath } from "@/lib/api/solutions";
import { postNumberIn } from "@/lib/post-number";

/**
 * The Solution an address segment names, read once per request for the metadata and the page, by
 * the rules `problemAt` reads a Problem's: the current address renders, the right number with any
 * other slug, or none, redirects with a 308 to the address `currentPathOf` builds, and anything
 * else is the 404 page, all before anything renders.
 */
export const solutionAt = cache(
  async (
    segment: string,
    currentPathOf: (solution: Solution) => string = solutionPath,
  ): Promise<Solution> => {
    const number = postNumberIn(segment);
    if (number === null) notFound();
    const solution = await readSolution(number);
    if (!solution) notFound();
    if (`/soluciones/${segment}` !== solutionPath(solution)) {
      permanentRedirect(currentPathOf(solution));
    }
    return solution;
  },
);

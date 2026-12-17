import { notFound, permanentRedirect } from "next/navigation";
import { cache } from "react";
import { type Problem, problemPath, readProblem } from "@/lib/api/problems";

// A number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

/**
 * The Problem an address segment names, read once per request for the metadata and the page.
 * `currentPathOf` builds the current address of the page being rendered from the Problem: its
 * own page by default, or one that hangs from it, such as its Report form.
 *
 * The number is everything before the first hyphen; the rest is a slug only there to be read
 * (ADR 0018). The current address renders; the right number with any other slug, or none,
 * redirects with a 308 to the current one, dropping the query string unless
 * `currentPathOf` writes one; anything else is the
 * 404 page. Next.js hands the segment over percent-decoded, so `1-a%2Db` renders as `1-a-b`:
 * RFC 3986 makes an encoded unreserved character the same address as the plain one. Both are
 * thrown before anything renders, so they are the response's real status.
 */
export const problemAt = cache(
  async (
    segment: string,
    currentPathOf: (problem: Problem) => string = problemPath,
  ): Promise<Problem> => {
    const hyphen = segment.indexOf("-");
    const digits = hyphen === -1 ? segment : segment.slice(0, hyphen);
    const number = Number(digits);
    // Past the largest safe integer a number would be read as a different one.
    if (!NUMBER.test(digits) || !Number.isSafeInteger(number)) notFound();
    const problem = await readProblem(number);
    if (!problem) notFound();
    if (`/problemas/${segment}` !== problemPath(problem)) {
      permanentRedirect(currentPathOf(problem));
    }
    return problem;
  },
);

import { readSolution, solutionPath } from "@/lib/api/solutions";
import { postAddressResolver } from "@/lib/post-address";

/**
 * The Solution an address segment names, or its redirect or the 404 page, by the rules of
 * `postAddressResolver`; read once per request for the metadata and the page.
 */
export const solutionAt = postAddressResolver(readSolution, solutionPath);

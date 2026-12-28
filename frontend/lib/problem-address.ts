import { problemPath, readProblem } from "@/lib/api/problems";
import { postAddressResolver } from "@/lib/post-address";

/**
 * The Problem an address segment names, or its redirect or the 404 page, by the rules of
 * `postAddressResolver`; read once per request for the metadata and the page.
 */
export const problemAt = postAddressResolver(readProblem, problemPath);

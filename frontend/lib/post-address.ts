import { notFound, permanentRedirect } from "next/navigation";
import { cache } from "react";
import { postNumberIn } from "@/lib/post-number";

/**
 * Builds the function that answers with the post an address segment names, for one kind of post:
 * `readPost` reads one of that kind by its number, or null when the person asking may see none
 * with it, and `pathOf` is the current address of its page. Call it once per kind, when a module
 * loads: each call has a cache of its own, and sharing one is what lets a page and its metadata
 * share a read.
 *
 * The function it builds takes `currentPathOf` too, which builds the current address of the page
 * being rendered from the post: its own page by default, or one that hangs from it, such as its
 * Report form.
 *
 * The number is everything before the first hyphen; the rest is a slug only there to be read
 * (ADR 0018). The current address renders; the right number with any other slug, or none,
 * redirects with a 308 to the current one, dropping the query string unless `currentPathOf`
 * writes one; anything else is the 404 page. Next.js hands the segment over percent-decoded, so
 * `1-a%2Db` renders as `1-a-b`: RFC 3986 makes an encoded unreserved character the same address
 * as the plain one. The redirect and the 404 are thrown before anything renders, so they are the
 * response's real status.
 */
export function postAddressResolver<Post>(
  readPost: (number: number) => Promise<Post | null>,
  pathOf: (post: Post) => string,
) {
  return cache(
    async (
      segment: string,
      currentPathOf: (post: Post) => string = pathOf,
    ): Promise<Post> => {
      const number = postNumberIn(segment);
      if (number === null) notFound();
      const post = await readPost(number);
      if (!post) notFound();
      const path = pathOf(post);
      const currentSegment = path.slice(path.lastIndexOf("/") + 1);
      if (segment !== currentSegment) permanentRedirect(currentPathOf(post));
      return post;
    },
  );
}

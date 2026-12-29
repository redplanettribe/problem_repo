import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  type CommentedPost,
  THREAD_ANCHOR,
  threadPath,
} from "@/lib/api/comments";

/**
 * How many Comments `post` has, on its card, linked to its thread, which its page shows with none
 * too. It is the count at the head of the thread, in the same words.
 */
export async function CommentCount({
  post,
  count,
}: {
  post: CommentedPost;
  count: number;
}) {
  const t = await getTranslations("CommentThread");
  return (
    <Link href={`${threadPath(post, 1)}#${THREAD_ANCHOR}`}>
      {t("title", { count })}
    </Link>
  );
}

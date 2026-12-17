import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

import {
  type PostedBy as PostedByMember,
  publicPagePath,
} from "@/lib/api/problems";

// One component, so the list, the page of a Problem or a Solution and a Public page never
// word the line differently; `post` is the kind of post, with which the words agree in gender. The Username
// links to its Member's Public page, at the folded form the API answers; "alguien que dejó el
// sitio" names nobody, so it stays plain text.
export async function PostedBy({
  post = "Problem",
  postedBy,
  createdAt,
}: {
  post?: "Problem" | "Solution";
  postedBy: PostedByMember | null;
  createdAt: string;
}) {
  const [t, format] = await Promise.all([
    getTranslations(post),
    getFormatter(),
  ]);
  const date = format.dateTime(new Date(createdAt), { dateStyle: "long" });
  const time = (chunks: ReactNode) => (
    <time dateTime={createdAt}>{chunks}</time>
  );
  // A post whose Member left the site is posted by nobody (ADR 0017).
  return postedBy === null
    ? t.rich("postedByNobody", { date, time })
    : t.rich("postedBy", {
        username: postedBy.username,
        date,
        time,
        member: (chunks: ReactNode) => (
          <Link href={publicPagePath(postedBy.usernameFolded)}>{chunks}</Link>
        ),
      });
}

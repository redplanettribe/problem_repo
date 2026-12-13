import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

import type { PostedBy as PostedByMember } from "@/lib/api/problems";

// One component, so the list and a Problem's page never word the line differently. The
// Username is plain text until the Public page exists to link to.
export async function PostedBy({
  postedBy,
  createdAt,
}: {
  postedBy: PostedByMember | null;
  createdAt: string;
}) {
  const [t, format] = await Promise.all([
    getTranslations("Problem"),
    getFormatter(),
  ]);
  const date = format.dateTime(new Date(createdAt), { dateStyle: "long" });
  const time = (chunks: ReactNode) => (
    <time dateTime={createdAt}>{chunks}</time>
  );
  // A Problem whose Member left the site is posted by nobody (ADR 0017).
  return postedBy === null
    ? t.rich("postedByNobody", { date, time })
    : t.rich("postedBy", { username: postedBy.username, date, time });
}

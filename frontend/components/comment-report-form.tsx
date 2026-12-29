import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { CommentBody } from "@/components/comment-body";
import { ReportForm, typedReportIn } from "@/components/report-form";
import { commentInThreadPath } from "@/lib/api/comments";
import { sendCommentReportPath } from "@/lib/api/reports";
import type { ReportableComment } from "@/lib/comment-thread";
import type { Query } from "@/lib/typed-in-query";

/** The metadata of the page with the Report form of a Comment, under a Post of either kind. */
export async function commentReportMetadata({
  postTitle,
}: ReportableComment): Promise<Metadata> {
  const t = await getTranslations("ReportPage");
  return {
    title: t("title", { subject: "Comment", title: postTitle }),
    // A form, not content: the page of the Comment's Post is the one to find.
    robots: { index: false, follow: false },
  };
}

/**
 * The page with the Report form of a Comment, a Reply or not, under a Post of either kind, which shows
 * the Comment above the form. A refused form comes back with what was typed, from `query`.
 */
export function CommentReportForm({
  reported: { post, postTitle, page, comment },
  query,
}: {
  reported: ReportableComment;
  query: Query;
}) {
  return (
    <ReportForm
      subject="Comment"
      title={postTitle}
      action={sendCommentReportPath(comment.number)}
      cancelHref={commentInThreadPath(post, page, comment.number)}
      error={query.error}
      typed={typedReportIn(query)}
    >
      <div className="reported-comment">
        <CommentBody post={post} page={page} comment={comment} />
      </div>
    </ReportForm>
  );
}

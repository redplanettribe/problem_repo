import type { Metadata } from "next";
import {
  CommentReportForm,
  commentReportMetadata,
} from "@/components/comment-report-form";
import { reportableCommentAt } from "@/lib/comment-thread";

type Props = PageProps<"/soluciones/[address]/comentarios/[comment]/reportar">;

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { address, comment } = await params;
  return commentReportMetadata(
    await reportableCommentAt("solution", address, comment),
  );
}

// The Report form of one Comment under a Solution, at the Comment's address followed by /reportar.
export default async function CommentReportPage({
  params,
  searchParams,
}: Props) {
  const { address, comment } = await params;
  const [reported, query] = await Promise.all([
    reportableCommentAt("solution", address, comment),
    searchParams,
  ]);
  return <CommentReportForm reported={reported} query={query} />;
}

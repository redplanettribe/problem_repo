import { redirectToComment } from "@/lib/comment-thread";

// The address of one Comment under a Solution, which shows nothing itself: it redirects while it
// renders to the page of the thread that holds the Comment (ADR 0029).
export default async function CommentAddressPage({
  params,
}: PageProps<"/soluciones/[address]/comentarios/[comment]">) {
  const { address, comment } = await params;
  return redirectToComment("solution", address, comment);
}

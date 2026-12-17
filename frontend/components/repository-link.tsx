import {
  type Repository,
  repositoryAddress,
  repositoryUrl,
} from "@/lib/api/solutions";
import { OutsideLink } from "./outside-link";

/** A Repository's host and path, in monospace, as the link to it on its host. */
export function RepositoryLink({ repository }: { repository: Repository }) {
  return (
    <OutsideLink className="repository-link" href={repositoryUrl(repository)}>
      {repositoryAddress(repository)}
    </OutsideLink>
  );
}

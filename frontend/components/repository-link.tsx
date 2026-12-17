import { type Repository, repositoryAddress } from "@/lib/api/solutions";
import { OutsideLink } from "./outside-link";

/** A Repository's host and path, in monospace, as the link to it on its host. */
export function RepositoryLink({ repository }: { repository: Repository }) {
  const address = repositoryAddress(repository);
  return (
    <OutsideLink className="repository-link" href={`https://${address}`}>
      {address}
    </OutsideLink>
  );
}

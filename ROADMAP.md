# Roadmap

What Problem Repository does today, what is being built, and what comes after, in the order we intend to build it.
It has no dates: the project is built by volunteers, so the order is the commitment.
The words in bold are defined in [`GLOSSARY.md`](GLOSSARY.md).

Each entry is one outcome a person can see on the site.
An entry becomes work when a maintainer writes its spec and splits it into issues; the entry then links to that spec.

## Shipped

- **The Problems list.**
  Anyone can read the **Problems** on the site, newest first ([spec #31](https://github.com/redplanettribe/problem_repo/issues/31)).
- **Member login.**
  A person logs in with a **Login code** sent to their email, picks a **Username** and becomes a **Member**; they can log out and leave the site ([spec #120](https://github.com/redplanettribe/problem_repo/issues/120)).
- **Each Problem has its own page.**
  A **Problem** gets an address that can be shared and found by search engines ([spec #188](https://github.com/redplanettribe/problem_repo/issues/188)).
- **A Member posts a Problem.**
  A **Member** posts a **Problem** from the form at `/publicar`, and it shows who it was **posted by**.
  The site opens with the least moderation it can: anyone can report a post to the **Operator**, and a maintainer can hide it and block whoever posted it ([spec #202](https://github.com/redplanettribe/problem_repo/issues/202)).
- **A Member votes for a Problem.**
  A **Vote** says the **Problem** deserves a **Solution**: every **Problem** shows its count of **Votes**, a **Member** casts and withdraws theirs from the list and from the **Problem's** page, and the list can be ordered by **Votes**, so people who build know where the need is greatest ([spec #237](https://github.com/redplanettribe/problem_repo/issues/237)).
- **A Member edits or removes what they posted.**
  A **Member** edits the **Problems** they posted and removes them, which erases them at once; a maintainer can remove any **Problem** from the command line.
  A **Member's** **Public page** lists the **Problems** they posted, and every **Username** shown beside a **Problem** links to it ([spec #249](https://github.com/redplanettribe/problem_repo/issues/249)).
- **Anyone searches Problems by keyword.**
  Every page's header has a search box; a search finds **Problems** by the words of their title, **Place** and description, with or without accents, and when nothing matches it offers similar **Problems**, so many typos still find what was meant ([spec #268](https://github.com/redplanettribe/problem_repo/issues/268)).
- **Images on Problems, and an Avatar.**
  The **Member** who posted a **Problem** adds up to three **Images** to it, shown whole on its page, and deletes them; a **Member** chooses an **Avatar**, shown beside their **Username** on their **Public page**.
  Only a cleaned copy of each picture is kept, without its location; an **Image** of a **Hidden** **Problem** is seen by its poster alone, and a maintainer can erase one **Image** or one **Avatar** from the command line ([spec #281](https://github.com/redplanettribe/problem_repo/issues/281)).
- **Categories and tags on Problems.**
  A **Member** files a **Problem** under one to three **Categories** and may give it up to six **Tags**; the list narrows by either, and keyword search finds a **Problem** by them ([spec #311](https://github.com/redplanettribe/problem_repo/issues/311)).
- **A Member posts a Solution.**
  A **Solution** has a public source **Repository** and **addresses** at least one **Problem** on the site, and each **Problem's** page lists its **Solutions**; its poster edits and removes it, and adds up to three **Images** to it, and a **Member's** **Public page** lists the **Solutions** they posted.
  Search finds **Solutions** apart from **Problems**, by their name, their **Repository's** path and their description, and one list holds every **Solution**.
  With it the site is open for posting, ready to be announced in Quito ([spec #333](https://github.com/redplanettribe/problem_repo/issues/333)).
- **Solutions beside Problems, and Votes on them.**
  A **Member** gives a **Solution** a **Vote**, which says it deserves to be used, and the list of every **Solution** can be ordered by **Votes**: this is what the roadmap called "Rating Solutions".
  A **Solution** carries **Categories** and **Tags** of its own, by which its list narrows and search finds it.
  A **Member** posts one starting from its **Repository**, for a **Problem** on the site or a new one written in the same form, and the home page shows the most voted **Problems** and **Solutions** side by side ([spec #402](https://github.com/redplanettribe/problem_repo/issues/402)).
- **Comments and Replies.**
  A **Member** writes a **Comment** under a **Problem** or a **Solution**, or a **Reply** to one, and edits and removes theirs; anyone reads the thread at the foot of the page, and every card counts its **Comments**.
  A **Member** finds all of theirs on a private list, and may remove them all as they leave; anyone can report a **Comment**, and a maintainer can hide it or remove it ([spec #480](https://github.com/redplanettribe/problem_repo/issues/480)).
- **Votes on Comments.**
  A **Member** gives a **Comment**, or a **Reply**, a **Vote**, which says it deserves to be read, and withdraws it from the same place.
  A thread opens with its most voted **Comments**, and a link reads it newest first instead ([spec #516](https://github.com/redplanettribe/problem_repo/issues/516)).

## Now

Nothing is being built: the next entry becomes work when a maintainer writes its spec.

## Next

Committed, and built in this order now that the site is open for posting.

- **Mentions and Notifications**: a **Member** names another in a **Comment** with `@` and their **Username**, and the site tells a **Member** when somebody mentions them, replies to them or comments on their **Post**, or when a **Solution** addresses their **Problem**.
- **The state of a Solution**: whether it is an idea, in progress or usable today.

## Later

Wanted, in no order, and not yet specified.

- A **Member** offers to help with a **Problem** or a **Solution**.
- Linking a GitHub account to a **Member**.
- Links to a **Solution's** social networks, and the roles of the people behind it.
- Search by meaning rather than by keyword, and then a feed that follows a **Member's** preferences.
- An MCP server, or an agent that guides a person through the catalogue.
- Fuller moderation: moderators, a review queue, and limits on a **Member** who abuses the site.

## In the drawer

Ideas from the first brainstorming that nobody has refused and nobody has committed to.
Each waits on a question that has to be answered before it can move up.

- **A forum.**
  Would it do anything that **Comments**, GitHub Discussions and the WhatsApp group do not?
- **Gamification**, such as points or badges.
  What activity is worth rewarding? The site needs activity first.
- **Donors.**
  Who receives and accounts for the money? Until that is answered, a **Solution** can link to its own donations page.
- **Tracking how much a Solution is used.**
  How can it be measured without collecting more about people than the **Privacy notice** promises?
- **Login with a social network.**
  **Members** log in with an emailed **Login code** ([ADR 0012](docs/adr/0012-members-log-in-with-an-emailed-one-time-code.md)); what would a second way add that is worth depending on another company?

## How to get involved

- **Build something on the roadmap.**
  Only issues labelled `ready-for-human` or `ready-for-agent` are open to take; [`CONTRIBUTING.md`](CONTRIBUTING.md#triage-and-claiming-work) explains how to claim one.
  An entry with no spec yet is not ready to build: a pull request for it will be redirected to an issue first.
- **Propose a change to the roadmap**, such as a new entry, a different order, or an answer to a question in the drawer.
  Use the "Propose an improvement" [issue form](https://github.com/redplanettribe/problem_repo/issues/new/choose).
- **Talk it over first** in the [WhatsApp group](https://chat.whatsapp.com/JgDXY8S0rKg0S3X5zkBv69) or in [GitHub Discussions](https://github.com/redplanettribe/problem_repo/discussions).

The maintainers update this file in the pull request that opens or closes a spec, and move finished entries to Shipped.

> Status: approved
> Last updated: 2026-11-26
> Mode: new-project

# Plan: published-lists

## Order

1. HU-06: first, because `flagscope/feature-lists` is empty. Until a real scanned list is published there, nothing can be downloaded, so HU-07 and HU-08 cannot be observed.
2. Publishing the first list: the user scans build 26300.10075, prepares it with HU-06, and submits it to `flagscope/feature-lists` through a pull request. This is a step of the user's, not a story.
3. HU-07: depends on that first published list.
4. HU-08: depends on HU-07 for downloading published lists, and on the installed build having no published list while another revision of its major build has one. This situation was observed on 2026-12-11 (installed build 26300.10251, published 26300.10075).

## Dependencies

- HU-07 and HU-08 need the saved-list mechanism of `find-feature-ids` HU-05.
- HU-06 needs to know whether the local list came from a scan; HU-05's saved list does not record that yet, so HU-06 adds it.
- HU-08's criteria CA-08.1 to CA-08.3 were observed on 2026-12-11 with one published revision of the major build. CA-08.4 needs a Windows major build with no published folder.

## Risks

- A newly merged list is visible through the GitHub API at once, but `raw.githubusercontent.com` answered 404 for a few minutes after PR #1 was merged (observed 2026-11-27). HU-07 must treat a missing list as "not published yet", not as an error.

- HU-08 stays in progress until CA-08.4 is observed, which needs a Windows major build with no published folder in `flagscope/feature-lists`. That may take a long time.
- Without automated checks in `flagscope/feature-lists`, reviewers check contributed lists by reading them. On 2026-11-27 the user decided to add an automated format check to that repository (path matches the header, AD-16 header, `Name: ID` lines, sorted, unique names). It was built and verified as the feature `list-format-check` (HU-18, HU-19), merged on 2026-11-27.
- GitHub limits unauthenticated API requests to 60 per hour per IP address. Finding the nearest build lists a folder through that API, at most one request per run.
- The folder listing shows at most 1,000 entries per folder and is not paginated. A major build with more published revisions than that could hide the nearest one from the choice (AD-50, `shortcut:` comment in the code).
- The listing can show a revision that `raw.githubusercontent.com` still answers with 404, for a few minutes after a merge, as for the exact list. The installed revision is excluded from the nearest choice (AD-50), so an offer can name another revision, or none, until the raw file is served. Repeating the command later gives the settled answer.

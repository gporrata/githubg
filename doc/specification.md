# githubg

githubg is a local desktop application for the pull requests authored by the
signed-in GitHub user, and for the Jira tickets assigned to that user in the
current sprint. Each ticket shows the open pull requests that belong to it.

githubg-rust is the Rust and Dioxus implementation of this contract. The
sections below describe what the application does. They leave the interface
toolkit, module layout, and persistence format to that implementation.

This document describes the current product. It supersedes older notes that
describe a Reviews tab, a team-member picker, or a browser OAuth flow for Jira.
Those are outside this specification. The current product has two tabs, Open
PRs and Jira, and Jira uses a site URL, an email address, and an API token.

## Desktop shell

The application is named githubg. The window title is githubg. The window opens
at 1180 by 780 points and does not shrink below 960 by 640.

A second launch focuses the window that is already running. If that window is
minimized or hidden, the launch restores it and brings it forward. The second
process then exits.

Closing the last window quits the application, except on macOS, where the
process keeps running and opening the application again shows the window.

On startup the application reads a GitHub token from `gh auth token`. It finds
`gh` on `PATH`, then in `/opt/homebrew/bin`, `/usr/local/bin`, and `~/.local/bin`.
A launch from the Dock does not include the shell `PATH`. The token
is kept for the life of the process. The application does not ask the user for
a personal access token and does not write one to its own store. When the
GitHub CLI is missing, the command fails, or the token is empty, the
application shows a dialog titled `githubg startup failed` and quits without
opening the window.

- An empty token uses `GitHub CLI did not return an auth token.`
- A missing CLI or a failed command uses "githubg requires the GitHub CLI to be installed and authenticated. Run `gh auth login`, then start githubg again."
- Any other startup failure uses `githubg could not start because an unexpected startup error occurred.`

`http` and `https` links open in the default browser. The application window
does not navigate to those URLs. Any other link stays inside the application.

## Local state

The application remembers the following on this machine. Nothing in this list
is synced to GitHub or Jira.

| Item | Rule |
| --- | --- |
| Theme | One of `system`, `light`, `dark`, `github-dark`, `solarized-light`. The default is `system`. |
| Refresh interval | Milliseconds between Open PR refreshes. The default is 120000. A stored value below 30000 is invalid. The settings window does not edit this value. |
| Jira connection | Site URL, email, API token, and the Jira cloud id discovered for that site. Absent until a token is verified. |
| Merge method | The last merge method chosen for a pull request, keyed by that pull request's stable GitHub id. The default is `SQUASH`. |
| Merged pull requests | For each pull request merged from this application: merge time, `owner/name`, merge commit id, and the time post-merge workflow runs completed, when that time is known. |

Disconnecting Jira removes the stored Jira connection. The other items stay.

## Screen

The window is three rows: a 72-point header, a scrolling content region, and a
56-point footer.

The header starts with the white application icon at 30 points and the word
githubg. The tabs sit on the bottom edge of the header. The tabs are Open PRs
and Jira, in that order. The Open PRs tab is selected on launch. The selected
tab uses strong text, the surface color, and a 3-point accent underline. The
other tab uses muted text.

The content region is padded 20 points on the sides and 18 points on the top
and bottom. The column is centered and at most 1180 points wide. Each tab shows
one panel with a heading, a count pill, and either a list or an empty state.
The count pill uses accent text on the accent color.

The footer has a refresh control and the number of seconds until the next
automatic Open PR refresh. The number uses tabular figures, stays at zero or
above, and updates every second. The other side of the footer has Settings. When
a Jira connection is stored, that side also has a control whose visible label
is `Jira` and whose accessible name is `Disconnect Jira`.

The refresh control's accessible name is `Refresh pull requests` on both tabs.
It refreshes the tab that is visible. It is disabled while that tab's refresh
is already running. On the Jira tab it is also disabled until the current
credentials are verified.

Settings is a compact modal. It has the heading Settings and a close control
named `Close settings`. The only field is Theme. The choices display as
`system`, `light`, `dark`, `github dark`, and `solarized light`. Choosing a
theme applies it immediately and stores it. The close control dismisses the
modal.

An earlier team-member modal remains unreachable. This specification does not
include it.

## Refresh

Open PR loading and Jira loading each ignore a new request that starts while
the same request is already running.

Open PRs load when the window opens and again at every refresh interval. The
countdown is the time left in that interval. A manual refresh does not restart
the countdown. Changing the stored interval restarts the timer from a full
interval.

The first Open PR load replaces the list with `Loading pull requests.` A later
load keeps the cards on screen and spins the refresh icon. A failure replaces
the list with the error text. A thrown value that has no message uses
`Unable to load pull requests.` An empty success uses `No open PRs loaded.`

The Open PR count pill is the number of cards on screen, including merged pull
requests that are still visible. The dock or taskbar badge is different: it
counts only cards whose state is `OPEN`. A count of zero clears the badge. A
failed load leaves the previous icon and badge in place. Before the first
successful load, the icon is white and the badge is empty.

Jira does not refresh on the interval. Jira loads when the current credentials
become verified, including when that happens while the Open PRs tab is
selected. The first load uses `Loading Jira tickets.` A later manual refresh
keeps the cards and spins the icon. A failure replaces the list with the error
text, or `Unable to load Jira tickets.` when the failure has no message. A
successful load with nothing to show uses `No current-sprint Jira tickets loaded.`

## Open PR list

The list is the union of three sets, with duplicates collapsed by pull request
id. When the same id appears more than once, the copy from the latest set in
this list wins.

1. Open pull requests authored by the signed-in user in repositories that are
   not archived. The search is `is:pr is:open archived:false author:<login>`.
2. Pull requests authored by that user that merged on the local calendar day.
   The search lower bound is `is:pr is:merged archived:false author:<login> merged:>=<utc-date>`,
   where `<utc-date>` is the UTC calendar date of local midnight. The
   application then keeps a result only when its merge time falls on today's
   local calendar day.
3. Pull requests merged from this application that are still inside the
   post-merge window in "Merged pull requests that stay visible". Each of those
   cards is marked as having active post-merge work.

Search results are read 50 at a time until GitHub reports no further page.

### Sort

Cards sort by these keys, in order:

1. A pull request with no ticket key sorts after one that has a ticket key.
2. Branch name, compared numerically and without case.
3. Ticket key, with the same numeric comparison. A missing key sorts after a
   present key.
4. Repository `owner/name`, in normal case-sensitive order.

### Ticket key

The ticket key is the first match of `[A-Za-z]+-[0-9]+` in the branch name,
stored in lowercase. The title is not parsed for this field. A branch of
`feature/ABC-12-fix` has the key `abc-12`.

### Fields gathered for each pull request

The application reads the signed-in login, then these pull request fields:

- stable id, database id, number, title, URL, state, draft flag
- created, updated, and merged times
- repository id, repository name, and `owner/name`
- author login
- head branch name and the latest commit id
- mergeability: `MERGEABLE`, `CONFLICTING`, or `UNKNOWN`
- merge state: `BEHIND`, `BLOCKED`, `CLEAN`, `DIRTY`, `DRAFT`, `HAS_HOOKS`,
  `UNKNOWN`, or `UNSTABLE`
- review decision: `APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`, or none
- issue comment count
- the latest 50 reviews, with state, submit time, and author login and id
- whether any review request exists
- up to 100 review threads, plus the total thread count
- up to 10 comments on each of those threads: id, URL, body text, created time,
  and author login
- the latest commit's combined check state: `EXPECTED`, `ERROR`, `FAILURE`,
  `PENDING`, `SUCCESS`, or none
- up to 50 check contexts on that commit, including check name, conclusion,
  status, details URL, status context name, state, and target URL

The comment count shown on the card is the issue comment count plus the review
thread count. It uses the total thread count, so a thread past the 100-thread
page still counts.

## Pull request state

`hasConflicts` is true when mergeability is `CONFLICTING` or the merge state is
`DIRTY`. The conflict rules below also require the pull request to be `OPEN`.

`canBeMerged` is true when the pull request is `OPEN`, mergeability is
`MERGEABLE`, and the merge state is `CLEAN`, `HAS_HOOKS`, or `UNSTABLE`.

An approved block reason exists only for an `OPEN` pull request whose review
decision is `APPROVED`. The first matching reason wins.

| Order | Reason | Condition |
| --- | --- | --- |
| 1 | `conflicts` | The pull request has conflicts. |
| 2 | `failed-checks` | The combined check state is `ERROR` or `FAILURE`. |
| 3 | `out-of-date` | The merge state is `BEHIND`. |
| 4 | `actions-pending` | The combined check state is `EXPECTED` or `PENDING`. |

A requested-change reviewer is an author whose latest decisive review on the
pull request is `CHANGES_REQUESTED`. Decisive reviews are `APPROVED` and
`CHANGES_REQUESTED` reviews that have an author id and a submit time. The
latest submit time wins for each author login. The resulting people are sorted
by login. The application computes this list only when the review decision is
`CHANGES_REQUESTED`.

Unaddressed requested changes require the review decision to be
`CHANGES_REQUESTED` and any one of these:

- at least one loaded thread is neither resolved nor outdated
- no thread was loaded
- the number of loaded threads is less than the total thread count

Addressed requested changes require all three of these:

- the review decision is `CHANGES_REQUESTED`
- the changes are not unaddressed
- a review request is pending

Commented-and-pending review means the comment count is greater than zero and
the review decision is `REVIEW_REQUIRED` or absent.

### Review label

The first matching label is shown.

| Order | Label | Condition |
| --- | --- | --- |
| 1 | `Approved` | The review decision is `APPROVED`. |
| 2 | `Review Pending / Changes addressed` | The requested changes are addressed. |
| 3 | `Changes requested` | The review decision is `CHANGES_REQUESTED`. |
| 4 | `Commented` | The pull request is commented and pending review. |
| 5 | `Review pending` | Any other pull request. |

### Merge label

A card that has just been merged in this window uses `Actions running` until a
later load shows it merged without active post-merge work. Otherwise the first
matching label is shown.

| Order | Label | Condition |
| --- | --- | --- |
| 1 | `Merging` | A merge is in progress. The loader sets this flag to false. The button's own busy label covers the click. |
| 2 | `Actions running` | The state is `MERGED` and post-merge work is active. |
| 3 | `Merged` | The state is `MERGED`. |
| 4 | `Conflicts` | The open pull request has conflicts. |
| 5 | `Failed Checks` | The approved block reason is `failed-checks`. |
| 6 | `Out of Date` | The approved block reason is `out-of-date`. |
| 7 | `Actions Pending` | The approved block reason is `actions-pending`. |
| 8 | `Blocked` | The pull request cannot be merged. |
| 9 | `Ready` | Any other pull request. |

### Card color

The card has a 5-point left border. The first matching tone supplies that
color, before the draft and activity rules below replace it.

| Order | Tone | Left border | Condition |
| --- | --- | --- | --- |
| 1 | merged | `#60a5fa` | The state is `MERGED`. |
| 2 | conflicts | `#c83f49` | The open pull request has conflicts. |
| 3 | blocked | `#c83f49` | The approved block reason is `failed-checks` or `out-of-date`. |
| 4 | changes requested | `#c83f49` | The changes are unaddressed, or the pull request is commented and pending review. |
| 5 | mergeable | `#2f8d63` | The pull request can be merged. |
| 6 | quiet | warning color | Any other pull request. |

A draft then paints that left border `#a6a6a6`.

A highlighted card paints every side of the border in the accent color and adds
an accent ring. Highlighting scrolls the card to the center of the content
region and clears after 2.4 seconds.

A card with work in progress paints every side in the warning color and pulses
a warning ring. Work in progress means a merge, branch update, or workflow
rerun is running, the card was just merged locally, the loader reports a merge
in progress, or the pull request is merged and post-merge work is active. When
the platform asks for reduced motion, the pulse is replaced by a static warning
ring. This activity border wins over highlight, draft, and tone.

### Application icon

The header icon stays white. The dock or window icon changes after each
successful Open PR load. The first matching color wins.

| Order | Icon | Condition |
| --- | --- | --- |
| 1 | red | Any open pull request has conflicts, any approved pull request is blocked by failed checks or by being behind, any pull request has unaddressed requested changes, or any pull request is commented and pending review. |
| 2 | green | Any pull request can be merged. |
| 3 | light blue | Any pull request is merged, has active post-merge work, or has a merge in progress. |
| 4 | yellow | Any non-draft pull request has addressed requested changes, or its review decision is `REVIEW_REQUIRED` or absent. |
| 5 | grey | Any pull request is a draft. |
| 6 | white | Any other list, including an empty list. |

The six icons are the existing githubg images `icon-white.png`,
`icon-red.png`, `icon-green.png`, `icon-light-blue.png`, `icon-yellow.png`, and
`icon-grey.png`. On macOS the dock shows the icon and the badge text. On other
platforms the window shows the icon and the numeric badge.

An approved pull request whose checks are still pending does not by itself
select the red icon. If that pull request can also be merged, the icon is
green. If it cannot be merged and no earlier or later rule matches, the icon
is white and the card uses the quiet border. Its merge label is still
`Actions Pending`.

## Pull request card

The card starts collapsed. The header is the title, a meta line, and two icon
buttons. A disclosure control sits before the title when the rules below
include it.

The disclosure control is named `Expand PR details` or `Collapse PR details`.
Collapsed, it shows a right-pointing chevron. Expanded, it shows a downward
chevron. The number of review threads on the card sits beside the chevron. The
meta line shows `owner/name`, `#<number>`, and the branch name. The first icon
button shows a git mark and is named `Open on GitHub`. It opens the pull
request URL in the browser. The button beside it shows a copy mark and is
named `Copy pull request link`. It copies that URL to the clipboard. After a
successful copy the mark becomes a check and the name becomes
`Copied pull request link` until the check clears.

The disclosure is absent when the card has no review threads and no action
buttons. It is absent when the card has no review threads and workflow jobs
can be rerun, when the card has no review threads and the merge control is
shown, and when the card has no review threads and the update control is
shown. That card shows the action row, and it leaves out
`No review threads.` It is absent when the card has one review thread,
workflow jobs cannot be rerun, the merge control is hidden, and the update
control is hidden. That card shows the thread, and it shows the action row
when one of the actions below applies.

Under the header, four facts read Created, Comments, Review, and Merge.
Created uses the user's locale with a short month, a numeric day, and a numeric
year. Review and Merge use the labels above.

When the disclosure is present, review threads and the action row appear only
while it is expanded. Each thread shows `path` or `path:line` when a line is
present, the first comment's body, and a `Thread` link to that comment's URL.
A thread with no comment text uses `No comment text available.` and has no
Thread link. Resolved and outdated threads stay in the list. They have no
extra label. Their effect on color and review text is the state rules above.
An expanded card whose loaded page contains no threads says `No review threads.`

Action errors use danger text and stay until the next attempt. They appear
with the action row.

### Request re-review

The row shows `Request re-review` when at least one requested-change reviewer
exists. The click asks GitHub to request a review from those people and to keep
reviewers who were already requested. The busy label is `Requesting`. A failure
uses the error message, or `Review request failed.` The list reloads after
success.

### Merge

The merge control is shown when the pull request can be merged, a merge click
is in progress, or this card has just been merged. The main button is disabled
unless the pull request can be merged and no merge or local post-merge state is
active.

The control is a split button. The main part runs the selected method. The
second part opens the method menu. The menu closes on a choice, on Escape, and
on a pointer press outside the control. Each choice shows a color swatch, a
label, and a description. The selected choice is marked.

The main button shows a merge-request icon beside its label. The mark is two
circles on a vertical line, with a second branch that leaves the upper right
and joins that line. The icon uses the button text color.

That main button and `Update Branch` use one font size, 13.5px. That size is
the average of the 16px size `Update Branch` inherits and the 11px
small-control size the merge button used before the two were matched. The
method menu and the rerun control keep their own sizes.

| Method | Menu label and button label | Description | Color |
| --- | --- | --- | --- |
| `SQUASH` | `Squash and merge` | The commits from this branch will be combined into one commit in the base branch. | accent |
| `MERGE` | `Create a merge commit` | All commits from this branch will be added to the base branch via a merge commit. | `#2f6fed` |
| `REBASE` | `Rebase and merge` | The commits from this branch will be rebased and added to the base branch. | `#b45309` |

The choice is loaded and saved per pull request id. A pull request with no
stored choice uses `SQUASH`. The busy label is `Merging`. A failure uses the
error message, or `Merge failed.` Success marks the card as having just merged,
records the tracking entry in "Merged pull requests that stay visible" when
GitHub returns a merge time and a merge commit id, and reloads the list.

### Rerun workflow jobs

This control is shown when the approved block reason is `failed-checks` and at
least one failed GitHub Actions run id was found. The split button defaults to
failed jobs. That choice is kept on the card until the card is closed. It is
not stored.

A failed run is a check run whose conclusion is `ACTION_REQUIRED`,
`CANCELLED`, `FAILURE`, `STARTUP_FAILURE`, or `TIMED_OUT`, or a status context
whose state is `ERROR` or `FAILURE`. The run id is the number in
`/actions/runs/<id>` in the check's details URL or the status context's target
URL. The same id is kept once. The displayed name is the check name, the status
context name, or `GitHub Actions`.

| Mode | Menu label and button label | Description | Color |
| --- | --- | --- | --- |
| `failed` | `Rerun failed jobs` | Runs only the jobs that failed or were canceled in the workflow run. | danger |
| `all` | `Rerun all jobs` | Runs every job in the workflow run again, including jobs that already passed. | `#2f6fed` |

The busy label is `Rerunning`, with a spinning refresh icon. A failure uses the
error message, or `Rerun failed.` Success reloads the list. The request reruns
each collected run id. Failed mode reruns failed jobs. All mode reruns every
job.

### Update branch

`Update Branch` is shown when the pull request is open, its merge state is
`BEHIND`, and GitHub reports `viewerCanUpdateBranch`. The button stays visible
while the update runs. It shows an update icon, a clock with a circular arrow,
beside the label `Update Branch`. Its label uses the same 13.5px size as the
merge button. The button fill is the text color, which
contrasts with the card surface. The label and the icon use the surface color.
The icon's own background is the button fill.

The comment disclosure rules match the merge control. With no review threads,
the card shows the action row and leaves out the disclosure and
`No review threads.` With one review thread, the disclosure is present and the
thread and button stay collapsed until it is opened. With more than one review
thread, the disclosure is present.

The busy label is `Updating`, and the icon spins. A failure uses the error
message, or `Update branch failed.` Success reloads the list. The action
updates the pull request branch from its base branch.

## Merged pull requests that stay visible

A successful merge stores `mergedAt`, `owner/name`, and the merge commit id
under the pull request id when GitHub returns both the time and the commit id.

On each Open PR load, every stored entry is considered:

- An entry with a recorded workflow completion time is hidden.
- An entry whose merge time is more than 24 hours ago is hidden.
- Otherwise the application reads workflow runs for that repository and merge
  commit.
- When at least one run exists and every run has status `completed`, the
  application stores the current time as the workflow completion time and hides
  the pull request.
- When the lookup fails, or no run exists yet, the pull request stays visible.
- When any run is not completed, the pull request stays visible and is loaded
  with active post-merge work.

Hidden entries remain stored. They are skipped on later loads.

## Jira connection

The Jira panel is the connection form until the current URL, email, and API
token have been verified together. The form heading is `Jira access`. The
instruction link reads `Create an Atlassian token, then paste it here.` and
opens `https://id.atlassian.com/manage-profile/security/api-tokens`. Under that,
the form says `Required scopes: use classic scopes only.` and lists
`read:jira-work` and `read:jira-user`.

The fields are Jira URL, Email, and API token. The URL placeholder is
`https://[your company].jira.com`. The token field hides its value. A
verification in progress shows a spinner in the token field. A verification
error appears under the token field.

The application trims every field and removes trailing slashes from the URL.
When all three fields contain something, it waits 700 milliseconds after the
last edit and then verifies. Editing during that wait restarts it. A form that
already matches the verified values does not verify again.

Verification does all of the following before it stores anything:

1. Require a URL, an email, and a token. The missing-field messages are
   `Enter a Jira URL.`, `Enter your Atlassian email.`, and `Enter a Jira API token.`
2. Parse the URL. An unparseable URL uses `Enter a valid Jira URL.`
3. Require `https`. Any other scheme uses `Enter a secure Jira URL that starts with https://.`
4. Read the cloud id from `GET <site-url>/_edge/tenant_info`. A transport or
   HTTP failure is prefixed with `Unable to identify Jira site`. A body with no
   cloud id uses `Unable to identify Jira site: no cloudId returned for <site-url>.`
5. Call `GET https://api.atlassian.com/ex/jira/<cloud-id>/rest/api/3/myself`
   with HTTP Basic credentials `email:token`. A failure is prefixed with
   `Unable to verify Jira access`.

Success stores the normalized URL, email, token, and cloud id, and treats that
exact trio as verified. The form then hides. Failure stores nothing, clears the
verified trio and the ticket list, and shows the error. The form's fallback
text for a failure without a message is `Unable to verify Jira access.`

Clearing any field clears the error, the verified trio, and the ticket list.
It does not by itself delete a connection that was already stored.

The panel subtitle uses the last stored connection:

| Stored connection | Subtitle |
| --- | --- |
| Absent | `Not connected` |
| Email and site URL | `Connected as <email> to <site-url>` |
| Site URL only | `Connected to <site-url>` |
| Otherwise authenticated | `Connected` |

A failed edit of a stored connection leaves that stored connection in place, so
the subtitle can keep the previous sentence while the form is open. The
disconnect control remains available whenever a connection is stored.

Disconnect deletes the stored connection, clears the form, the error, the
verified trio, and the ticket list, and returns the subtitle to `Not connected`.

While the form is incomplete, the list area says `Jira is not connected.` and
`Enter your Jira URL, email, and API token to verify access.` When the fields
are complete and not yet verified, the heading is `Verifying Jira access.`
during the request and `Jira is not connected.` otherwise. The detail line is
`Fix the token or account details above.` when an error is visible, and
`Tickets will load after the token is verified.` when it is not.

## Jira ticket list

Tickets load from the stored connection. A missing connection uses
`Enter a Jira URL, email, and API token first.`

The application reads `/rest/api/3/field`, then searches with
`POST /rest/api/3/search/jql` on
`https://api.atlassian.com/ex/jira/<cloud-id>`. The request uses the stored
Basic credentials, asks for at most 100 issues, and uses this JQL:

```text
assignee = currentUser() AND sprint in openSprints() AND status in ("Ready", "In Progress", "Waiting for Review", "Waiting for Peer Review", "Needs Validation", "In Validation", "Failed Validation", "Blocked", "Done") ORDER BY Rank ASC
```

The requested fields are `summary`, `description`, `status`, the Sprint field
when it exists, and every story-point field that is found. Field names are
compared with surrounding space removed, inner whitespace collapsed, and case
ignored.

- Sprint is the field named `Sprint`.
- A story-point field is named `story points`, is named `story point estimate`
  or `story points estimate`, or contains `story point` and its custom schema
  contains `float`.

The summary is the summary string, or the issue key when the summary is not a
string. The status is the status name, or `Unknown`. The browse URL is
`<site-url>/browse/<key>`.

Description text is the Atlassian document walked in order. A string is kept. An
object's `text` string is kept. An object's `content` array is walked. Other
values contribute nothing. The pieces are joined with single spaces. A blank
description is shown as `No description.`

Story points are the first matching field that yields a finite number. A number
is used as itself. A non-empty numeric string is parsed. An object uses its
`value` property through the same rules. No match is shown as `Unknown`.

Sprint values may be a list, an object with `id`, `name`, `state`, `startDate`,
and `endDate`, or the older bracketed string that contains those same
`name=<value>` pairs. A value without a name is ignored. A sprint is active
when its state is `active`, ignoring case.

The current sprint is chosen from the active sprints on the returned issues.
The same name is kept once, preferring the more recent copy. Recency is the
first difference among these keys, with a missing value sorting before a
present value:

1. End date, or start date when the end date is missing.
2. Numeric sprint id.
3. The last integer in the sprint name.
4. The sprint name in normal string order.

The most recent sprint name is the current sprint. Every visible ticket shows
that name. When no active sprint exists, a ticket shows its own active sprint
name, or the last sprint attached to the issue, or `Current` when it has none.

An issue is shown only when it belongs to the current sprint, if a current
sprint was chosen. A `Done` issue has one more requirement: that sprint must be
active on the issue. When no current sprint was chosen, issues that are not
`Done` stay, and a `Done` issue stays only when it has an active sprint. The
search order is preserved.

The count pill is the number of tickets shown.

## Jira card

The card is collapsed at first. Its left border is 5 points. `Failed Validation`
uses `#c83f49`. `Done` uses `#60a5fa`. Every other status uses the accent color.

The header is a disclosure control, the summary, a meta line with the issue key
and the status, and a Jira link. The disclosure control is named
`Expand Jira ticket details` or `Collapse Jira ticket details`. The link opens
the browse URL and its visible label is `Jira`.

The facts are Sprint, Points, Open PRs, and Status. Open PRs is the number of
linked pull requests. Points and Sprint use `Unknown` and `Current` as above.

The expanded card has a Description section and an Open pull requests section.
The description is the plain text above. Each linked pull request is a button
labeled `<owner/name> #<number>`. No links uses `No open PRs linked.`

Choosing a linked pull request selects the Open PRs tab and highlights the card
with that pull request id. If that card is not on the list, the tab still
changes and nothing is highlighted.

## Linking a ticket to pull requests

A candidate is a loaded pull request whose state is `OPEN` and whose branch
yielded a ticket key. Merged pull requests are not candidates. The match is
case-insensitive. Any one of these is enough:

- the parsed ticket key equals the Jira key
- the branch name contains the Jira key
- the title contains the Jira key

Containment is literal, so a branch whose key is `abc-12` also contains
`abc-1`. Duplicate pull request ids are linked once.

## Appearance

The typeface is Inter, then the platform UI sans-serif. Text is antialiased.
Corners on cards, empty states, and menus are 8 points. Cards use a surface
fill and a light shadow. Empty states are dashed, centered, and at least 180
points tall. An error empty state uses the danger color for its text and
border. Lists of cards stack with 12 points between them.

The theme choices share one light palette, one dark palette, and one solarized
palette. `system` uses the light palette, and it uses the dark palette when the
platform requests dark mode. `light` uses the light palette. `dark` and
`github-dark` use the dark palette. `solarized-light` uses the solarized
palette. The theme is applied on the document before the stored value returns,
then replaced with the stored value.

| Token | Light | Dark | Solarized light |
| --- | --- | --- | --- |
| Application background | `#eef1f4` | `#121820` | `#f2eee3` |
| Surface | `#ffffff` | `#1b2430` | `#fffaf0` |
| Subtle surface | `#f8fafc` | `#151d27` | `#f8f1df` |
| Hover surface | `#eef6ff` | `#233143` | `#e8f3f0` |
| Text | `#20242b` | `#d7dde7` | `#27383a` |
| Strong text | `#111827` | `#f4f7fb` | `#173033` |
| Muted text | `#667085` | `#98a4b3` | `#6f7771` |
| Border | `#d9dee5` | `#303b49` | `#d9cfb7` |
| Strong border | `#cbd5e1` | `#465467` | `#c8ba9f` |
| Accent | `#2f7d6d` | `#4cae8b` | `#2d7f86` |
| Accent text | `#ffffff` | `#06140f` | `#ffffff` |
| Link | `#2367a2` | `#8fc7ff` | `#1f6c99` |
| Danger | `#b4232f` | `#ff7a85` | `#b1454a` |
| Warning | `#d9a321` | `#f0bf4b` | `#b78318` |

The header, footer, and collapsed card facts use the subtle surface or the
surface. Meta lines, fact labels, and the countdown use muted text. Fact labels
are uppercase. Links and the Jira pull request buttons use the link color.
Primary buttons use accent text on the accent color. The merge button's main
part and `Update Branch` share a 13.5px label.

## External interfaces

GitHub reads, merge, review requests, and branch updates use the GitHub GraphQL
API as the signed-in user. The operations are:

- the viewer login
- a pull request search, 50 items per page, following the end cursor
- pull requests by stable id, for the post-merge window
- `mergePullRequest` with method `SQUASH`, `MERGE`, or `REBASE`
- `requestReviews` for the requested-change reviewers, with `union` set so
  existing reviewers remain
- `updatePullRequestBranch` for `Update Branch`

GitHub Actions uses the REST API with the same token.

- Completion lookup: `GET /repos/<owner>/<repo>/actions/runs?head_sha=<merge-commit>&per_page=20`
  with API version `2022-11-28`. A failed response means the workflow is not
  treated as complete.
- Rerun: `POST /repos/<owner>/<repo>/actions/runs/<id>/rerun-failed-jobs` or
  `POST /repos/<owner>/<repo>/actions/runs/<id>/rerun`, with API version
  `2026-03-10`. A failed response is reported as
  `GitHub request failed: <status> <reason> <body>`.

Jira uses the cloud id and Basic authentication described in "Jira connection".
Field lookup, issue search, and the current-user check are the only Jira reads.
A failed Jira response is reported as `<prefix>: <status> <reason> <body>`. A
failed transport is reported as `<prefix>: <message>`.

## Failure behavior

A failed load, merge, review request, branch update, workflow rerun, or Jira
call leaves the application open and shows the message defined for that
surface. The application does not quit after startup succeeds.

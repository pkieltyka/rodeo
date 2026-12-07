# Factory

## Project

rodeo is a terminal UI for herdr-core (`hc`) with the key binds and visible elements of Herdr TUI 0.9.5, sharing spaces, tabs and panes with the Herdr desktop app. It is for people who run coding agents in hc terminals. Rust workspace (`crates/`: rodeo, hc, doc, config, vt; libghostty-vt built with zig 0.15), tools pinned in `mise.toml` (upstream's setup; mise is not installed on this machine). Read `AGENTS.md` and the docs it names before changing design, the app crate or user-visible features. hc owns every program; rodeo owns only the UI. Tests run against an isolated hc core and never touch the user's own terminals.

Done means all of these pass. libghostty-vt-sys needs zig 0.15.2 and the zig on PATH is newer, so cargo commands that build it run inside `nix shell nixpkgs#zig_0_15 -c` (`make build` does this itself). Run builds and tests outside the Claude sandbox: they need hc's socket and zig's cache. Unset `NO_COLOR` for tests: four ANSI tests fail with it set.

- Format: `cargo fmt --all --check`
- Lint: `nix shell nixpkgs#zig_0_15 -c cargo clippy --workspace --all-targets --locked -- -D warnings`; `nix shell nixpkgs#jactionlint -c jactionlint` when a workflow under `.github/` changes (jactionlint is not on PATH here)
- Type check: covered by clippy (`cargo check` under the same `nix shell` alone for a quick pass)
- Tests: `env -u NO_COLOR nix shell nixpkgs#zig_0_15 -c cargo test --workspace --locked` (each suite starts its own isolated hc core; some need `tmux`). Where mise and mbx are installed, `mise run check` runs the same checks with nextest.
- End to end: `make build`, then run `./bin/rodeo` against an isolated hc session (`make run ARGS="--session <scratch>"`) in a real terminal and exercise the changed feature; `docs/parity.md` stays accurate.

## Tasks

Tasks and bugs are GitHub Issues on pkieltyka/rodeo, managed with `gh`. Run from the checkout and always pass `-R pkieltyka/rodeo` (gh's default repo resolves to the upstream lukeed/rodeo); learn it with `gh issue --help`.

Only a person adds `ready`; the team never adds it. It means the operator may assign the issue without asking, not that a member may start it. At assignment, the tracker owner replaces it with `active`. Open issues with neither label are the backlog.

@pm owns tracker writes, or the operator when there is no @pm. Members report discoveries to that owner. Record owner, criteria, branch or commit, verdict and next step on the issue.

- List ready: `gh issue list -R pkieltyka/rodeo --label 'ready' --limit 100 --json number,title,labels`; list active with the same command and 'active' (if 100 come back, rerun with a higher `--limit`).
- Read: `gh issue view <issue> -R pkieltyka/rodeo --json title,body,comments`.
- Record: `gh issue comment <issue> -R pkieltyka/rodeo --body-file <file>`; create a backlog item: `gh issue create -R pkieltyka/rodeo --title '<title>' --body-file <file>` (no ready label).
- Assign: `gh issue edit <issue> -R pkieltyka/rodeo --remove-label 'ready' --add-label 'active'`.
- Finish: link the pull request when there is one; `gh issue close <issue> -R pkieltyka/rodeo` only after the merge is confirmed.

Never delete issues. Reconcile an uncertain write before retrying.

## Workflow

The team works through the ready items on its own. The owner sets direction; the team carries each ready item from plan to integration, then takes the next, and stops only for the owner's decisions.

At the five transitions named below, the tracker owner (pm, otherwise the operator) adds one state line to the **existing item** as the handoff happens. Include the transition, the branch and the relevant full SHA when known, the pending handoff's Factory message ID when one exists, and who does what next. Keep the item's existing next-action field current. Use the tracker's native format.

| Step | Handoff |
|---|---|
| 1. Direction | The owner marks an item ready. If it grows beyond the ask, the operator takes the scope decision back to the owner before assigning the extra work. |
| 2. Prepare | The operator names the writer, the follower when one is available, the issue, the criteria, the ticket branch and full base commit where applicable, the agreed checks and the risky assumption the follower should probe. Record **assigned**. For UI work, the operator or an architect asks the designer for screens and states before planning. The operator, an architect or pm can commission the researcher with a question, the decision it informs and a size limit. Each specialist gives the requester a file and a short report. |
| 3. Plan | The architect seeks architect-2's review when present. The operator decides after at most two plan rounds. Without an architect, lead-dev writes the nontrivial plan and the reviewer checks it once. Small fixes may skip planning; the rest of this step applies when there is a plan. The build handoff names one approved plan commit. For a shared-checkout developer, the operator commits the reviewed plan file. Fold later decisions into a new plan commit and confirm its SHA before the writer starts. Record **plan approved** with that SHA. |
| 4. Build | lead-dev writes, or frontend-dev writes a frontend ticket. A second developer follows the writer's commits and sends the writer and the operator focused evidence about the assigned risk. The writer runs the agreed suite and addresses one ordinary review request to the reviewer and the tracker owner. For separate reviews the writer sends the build handoff to the operator and the tracker owner. The tracker owner records **built** from that message ID and its branch and full SHA, or its identified diff for ordinary uncommitted work. |
| 5. Review | Before GUI/TUI acceptance, the designer checks the running flow and qa exercises the product through its real interface. The operator assigns uncovered checks to an available member. The planning architect checks fit when present. The writer requests ordinary review and replaces their own outstanding request when the head changes; the operator does this for separate reviews. Reviewers check the head before starting and again before giving their verdict, and report a mismatch. For ordinary uncommitted work, review the exact diff. Record the **verdict** against the reviewed head or diff; for separate reviews, after both verdicts are released. After two review rounds the operator decides. |
| 6. Integrate | Shared-checkout work is integrated through a pull request: the operator commits the reviewed change on the ticket branch, publishes it and squash-merges after approval. The operator verifies that the approvals name the exact head being integrated and that the required checks passed. A changed head returns to Review. Anyone authorized to push the integration branch, the operator included, first needs a full project suite pass on the candidate being integrated. |
| 7. Record and continue | On confirmed integration, the tracker owner records **merged** with the resulting commit (locally integrated, for a project without pull requests). The operator takes the next ready item without asking. |

- The operator assigns each step with acceptance criteria. Only pm writes the tracker when present. Without pm, the operator writes it. Record owner, criteria, branch or commit, verdict and next step.
- Choose the review level for each item when assigning it. **Low** gets a quick review of the exact change and a relevant check. **Normal** gets a full review, with fixes checked on the revised diff or commit before approval. In a shared checkout, the operator commits ordinary changes after review approval; an architect may commit its own. Keep the project's required checks, including exact-head approval for pull requests. The optional review tool has its own rules.
- Work that could lose data or touch security gets two separate reviews of the same exact commit. In a shared checkout, the operator commits the developer's changes on an authorized ticket branch before requesting both reviews. A developer with a worktree commits on their branch. Integrate only after both reviewers approve that commit and the required checks pass. Follow the skill's leading guide for separate verdicts. If only one reviewer is available, ask the owner how to staff the second.
- One item is in progress at a time. Its tasks may run in parallel when each writer has its own worktree; in a shared checkout only one task writes at a time.
- For a developer using `worktree = true`, the operator assigns a ticket branch name and full base commit. The developer confirms a clean tree and no Git operation in progress, then runs `git switch --no-track --no-overwrite-ignore -c <branch> <base-sha>` in their worktree and verifies the branch and HEAD. The developer publishes only their assigned ticket branch and PR. The operator handles merges.
- Every member reports to whoever assigned its work when it finishes, is blocked, or needs a decision. A member that is rate-limited or stuck says so; the operator reassigns.

## Notes

Enabled in `notes/`: `activity/` (the team's working notes), `research/` (findings the owner asked for), `discussions/` (records of meetings and their decisions). Follow the factory notes convention; search with rg.

`notes/private/` holds each person's own notes, ignored by Git. That person's team may read and search it, under the private-folder rule of the notes convention.

## Review

Reviews run in two lanes. A ticket integrates only after both reviewers approve the same exact head, except Low-level items, which need only the fast lane.

**Fast lane: the reviewer.** It reviews every plan and change itself and runs the `codex review` CLI as a second pass. Learn it with `codex review --help`. Use `codex review --uncommitted` for uncommitted work in the shared checkout, `codex review --base main` for a committed ticket branch, and `codex review --commit <sha>` for one commit. Pass the ticket's criteria and the risky assumption as the prompt argument (or `-` for stdin). Its output is input, not the verdict: verify each finding before adopting it.

**Deep lane: reviewer-2.** It runs codegenie on the committed head of a ticket branch at pull-request readiness, against its base. Learn it with `codegenie skill` and `codegenie review --help`; check it with `codegenie --help` and `codegenie provider auth-status`. Use the configured provider and model. Never pass `--post-github-comments` or anything else that publishes.

- Write a context file outside the worktree with `# Description` (the ticket's intent and criteria, from the issue and the review request) and `# Review hints` (the risky assumption and concrete paths to inspect; never "ignore X"). Each section stays under 4,000 characters.
- Run codegenie in the background so the pane stays free, one run per head, its output in a file named by the head SHA:

  ```sh
  d=${XDG_CACHE_HOME:-$HOME/.cache}/rodeo-codegenie; mkdir -p "$d"
  setsid codegenie review --base <base-sha> --head <head-sha> --context "$d/<head-sha>.context.md" --no-progress \
    > "$d/<head-sha>.md" 2>&1 < /dev/null &
  echo $! > "$d/<branch-slug>.pid"; echo <head-sha> > "$d/<branch-slug>.head"
  ```

- Preempt a stale run. When a new review request, a push or a message names a newer head for the same branch, the running review is stale: stop it at once with `kill -TERM -- -$(cat "$d/<branch-slug>.pid")` (the whole process group), confirm with `ps -o pid= -g <pid>` that nothing remains, then start a new run on the new head. Never report a verdict from a run whose head no longer matches the branch.
- Before the verdict, check that the branch head still equals the head in the `.head` file. Read the report's coverage and health sections: an incomplete or failed run is inconclusive, so cover the gaps yourself or rerun. Treat each finding as a lead and verify it in the code. Name the lane, the reviewed head and the tool coverage in the verdict. A run can take 30 minutes or more (`--max-time` caps it).
- In the shared checkout, reviewer-2 reviews only committed work; the operator commits on the ticket branch before requesting the deep lane. Do not make a developer commit just to satisfy the tool.

## Pull requests

Work reaches main only through a pull request on GitHub, repository pkieltyka/rodeo (the `origin` remote; never push to or open PRs on `upstream`). Ticket branches are `<user>/<ticket>`; the team merges only by squash merge. CI: the `ci` workflow (lint and test) runs on pull requests when Actions are enabled on the fork; until it reports, a full local pass of the Done checks on the PR head is the required check. The task record links its PR and closes only after a confirmed merge.
Run from the checkout. Learn the commands with `gh pr --help`; check access with `gh auth status`.

The owner permits the operator to publish ticket branches and open pull requests.
The owner permits the operator to squash-merge a reviewed pull request whose exact head is approved and whose required checks pass.

- The developer in its own worktree may push only its assigned ticket branch and open that branch's PR. Use `git push origin <branch>` and `gh pr create -R pkieltyka/rodeo --base main --head <branch>`. Later pushes update the PR. The operator publishes shared-checkout work with permission. Never force-push or push the integration branch as a developer. Only the operator merges.
- Wait for checks: `timeout 900 gh pr checks <branch> -R pkieltyka/rodeo --watch --interval 60`. Fit the command limit to the harness; restart the watcher if it times out with checks pending.
- Read head/checks/mergeability: `gh pr view <branch> -R pkieltyka/rodeo --json state,headRefOid,mergeable,mergeStateStatus,reviewDecision,statusCheckRollup`; comments/reviews: `gh pr view <branch> -R pkieltyka/rodeo --comments`.
- Review threads: `gh api graphql --paginate --slurp -F owner=pkieltyka -F repo=rodeo -F number=<pr> -f query='query($owner:String!,$repo:String!,$number:Int!,$endCursor:String){repository(owner:$owner,name:$repo){pullRequest(number:$number){headRefOid reviewThreads(first:100,after:$endCursor){nodes{id isResolved isOutdated path line comments(first:1){nodes{url}}} pageInfo{hasNextPage endCursor}}}}}'`. An unresolved thread has `isResolved` false; read its linked discussion.
- Merge, only with permission and a ready head: `gh pr merge <branch> -R pkieltyka/rodeo --squash --match-head-commit <sha>`. Confirm with the state command; a queued merge is not yet merged. Never force-push.

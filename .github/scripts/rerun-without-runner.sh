#!/usr/bin/env bash
# Runs again the failed jobs of a finished workflow run when the only thing
# that went wrong is that GitHub never gave a job a runner:
#
#     .github/scripts/rerun-without-runner.sh <run id> <attempt> [--dry-run]
#
# When GitHub has no free machine of a kind, a job waits about 15 minutes and
# is cancelled before its first step, with the annotation "The job was not
# acquired by Runner of type hosted even after multiple attempts". Nothing was
# wrong with the commit, so the failed jobs are run again, which queues for a
# machine once more.
#
# Nothing is re-run when:
#   - another job did not pass either. A re-run would not make that one pass,
#     and it would hide a test that fails only some of the time;
#   - a newer run of the same workflow, branch and event exists. It replaces
#     this one, and where the workflow has a concurrency group, re-running the
#     older run would cancel the newer;
#   - the attempt was the last of MAX_ATTEMPTS;
#   - the run has been re-run since the attempt, by hand or otherwise.
#
# With --dry-run it prints the decision and re-runs nothing, which also works
# on an attempt that is no longer the latest. Needs `gh`, GH_TOKEN and
# GITHUB_REPOSITORY. Used by rerun-without-runner.yml.
set -euo pipefail

usage="usage: rerun-without-runner.sh <run id> <attempt> [--dry-run]"
run_id="${1:?$usage}"
attempt="${2:?$usage}"
dry_run="${3:-}"
repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
if [[ ! "$run_id" =~ ^[0-9]+$ || ! "$attempt" =~ ^[0-9]+$ ]]; then
  echo "$usage" >&2
  exit 2
fi

# The first run and up to three re-runs: about an hour of waiting for a machine.
MAX_ATTEMPTS=4
# What GitHub writes on a job that never got a runner.
NO_RUNNER="was not acquired by Runner"
# A job that only reports on the others: when it runs and fails, one of them
# did not pass, so its failure is not a second failure. When it is itself left
# without a runner, it counts like any other job.
GATE_JOB="CI Success"

# Captured by the caller, so a failed request stops the script.
api() {
  gh api "$@" </dev/null | tr -d '\r'
}

names() {
  local joined
  printf -v joined '%s, ' "$@"
  printf '%s' "${joined%, }"
}

run="$(api "repos/$repo/actions/runs/$run_id" \
  --jq '.run_attempt, .head_branch, .event, .workflow_id, .head_repository.full_name, .run_number')"
{
  read -r latest_attempt
  read -r branch
  read -r event
  read -r workflow_id
  read -r head_repo
  read -r run_number
} <<<"$run"
if [[ ! "$run_number" =~ ^[0-9]+$ ]]; then
  echo "run $run_id has no run number: got '$run_number'" >&2
  exit 1
fi

# One line for each job that did not pass: id, runner id, name. Control
# characters leave the name, which a pull request from a fork chooses.
not_passed="$(api "repos/$repo/actions/runs/$run_id/attempts/$attempt/jobs?per_page=100" --jq '
  .jobs[]
  | select(.conclusion != null and .conclusion != "success" and .conclusion != "skipped")
  | "\(.id)\t\(.runner_id // 0)\t\(.name | gsub("[[:cntrl:]]"; " "))"')"

no_runner=()
others=()
while IFS=$'\t' read -r id runner name; do
  [[ -n "$id" ]] || continue
  # A job that started has its runner, so only a job that never did can have
  # been left without one. It also could not have written the annotation
  # itself: a job writes annotations from its steps, and it ran none.
  messages=""
  if [[ "$runner" == "0" ]]; then
    messages="$(api "repos/$repo/check-runs/$id/annotations" --jq '.[].message')"
  fi
  if [[ "$messages" == *"$NO_RUNNER"* ]]; then
    no_runner+=("$name")
  elif [[ "$name" != "$GATE_JOB" ]]; then
    others+=("$name")
  fi
done <<<"$not_passed"

if ((${#no_runner[@]} == 0)); then
  echo "No job was left without a runner."
  exit 0
fi
left="Left without a runner: $(names "${no_runner[@]}")."

if ((${#others[@]} > 0)); then
  echo "$left Did not pass either: $(names "${others[@]}"). Nothing is re-run."
  exit 0
fi

# Is a newer run of the same workflow, branch and event listed? A fork's
# branch can have the name of a branch here, so only runs from the same
# repository count.
#
# The question is not whether this run is the first of the list. Seconds
# after a run finishes, the list can come back without it, and an empty list
# does not say that a newer run exists.
newer="$(api -X GET "repos/$repo/actions/workflows/$workflow_id/runs" \
  -f branch="$branch" -f event="$event" -F per_page=20 \
  --jq "[.workflow_runs[] | select(.head_repository.full_name == \"$head_repo\" and .run_number > $run_number)][0].id // empty")"
if [[ -n "$newer" ]]; then
  echo "$left A newer run of $branch ($newer) has replaced this one. Nothing is re-run."
  exit 0
fi

if ((attempt >= MAX_ATTEMPTS)); then
  echo "$left Attempt $attempt is at the limit of $MAX_ATTEMPTS. Nothing is re-run: re-run it by hand."
  exit 0
fi

if [[ "$dry_run" != "--dry-run" && "$latest_attempt" != "$attempt" ]]; then
  echo "$left The run is on attempt $latest_attempt already. Nothing is re-run."
  exit 0
fi

echo "$left Running the failed jobs again (try $((attempt + 1)) of $MAX_ATTEMPTS)."
if [[ "$dry_run" != "--dry-run" ]]; then
  gh api -X POST "repos/$repo/actions/runs/$run_id/rerun-failed-jobs" --silent
fi

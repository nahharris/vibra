"""Measure the time from opening a pull request to green CI.

Reads GitHub's REST API with GET requests and the standard library only. It
downloads no code, log or artifact of a run. The clock of a pull request starts
when it is opened and stops at the first instant when every measured workflow
has passed on the head that is current at that instant. Failed, cancelled and
superseded revisions stay inside the elapsed time.

    GH_TOKEN=$(gh auth token) python3 .github/scripts/ci_latency.py \
        --repo owner/name --days 7 --markdown report.md --json report.json
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from itertools import groupby
import json
import math
import os
import re
import statistics
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

# Target seconds from opening to green, by class of change.
TARGETS = {"docs": 60, "test": 180, "isolated": 300, "shared": 600, "full": 1200}
KINDS = ("ordinary", "step", "stacked", "integration", "push")

# Crates that only the CLI and the conformance runner build on, or nothing does.
# A crate missing here counts as shared, so a new crate is never under-classed.
LEAF_CRATES = {"vibra-actors", "vibra-build", "vibra-cli", "vibra-codegen",
               "vibra-conformance", "vibra-lower", "vibra-schema"}
# Prose that host tests read. A change to it needs those tests.
READ_PROSE = ("docs/spec/", "docs/reference/", "docs/manual/tooling.md", "README.md",
              "docs/roadmap/v0.0.3/", "docs/roadmap/v0.0.2/m0/owners.md")
FIXTURES = ("conformance/", "examples/", "fuzz/")

# The first match names the category of a step.
STEPS = (
    ("cache", r"rust-cache|actions/cache|^(restore|save)\b.*\bcache"),
    ("artifacts", r"(up|down)load-(pages-)?artifact|^(up|down)load\b|^retain\b"),
    ("setup", r"^set up job|actions/checkout|rustup toolchain|cargo fetch|^install pinned|^fetch locked|^complete job"),
    ("build", r"^(build|compile)\b|^runtime archive"),
)
PARTS = ("held", "queue", "setup", "cache", "artifacts", "build", "run", "other")

PASSED = {"success", "skipped", "neutral"}
SEARCH_LIMIT = 1000  # GitHub returns no more results of one filtered run search.
OWN_WORKFLOW = ".github/workflows/ci-latency.yml"


def when(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def stamp(instant):
    return instant.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def between(start, end):
    return max(0, round((when(end) - when(start)).total_seconds()))


# Classification


def classify(paths):
    """The most demanding class that any changed path needs."""
    crates, needs = set(), set()
    for path in paths:
        source = re.match(r"crates/([^/]+)/", path)
        if path.startswith(READ_PROSE) or path.startswith(FIXTURES):
            needs.add("test")
        elif source and re.match(r"crates/[^/]+/tests/", path):
            needs.add("test")
        elif source:
            crates.add(source[1])
        elif path.startswith("stdlib/") or path == "Cargo.lock":
            needs.add("shared")
        elif (path.endswith(".md") or path.startswith("docs/roadmap/scratchpad/")
              or (path.startswith("docs/") and not path.endswith(".py"))):
            needs.add("docs")
        else:
            needs.add("full")
    if crates:
        needs.add("isolated" if len(crates) == 1 and crates <= LEAF_CRATES else "shared")
    return max(needs, key=list(TARGETS).index, default="full")


def pull_kind(base, head, default):
    standing = r"v\d+\.\d+\.\d+/m\d+"
    if base == default:
        return "integration" if re.fullmatch(standing, head) else "ordinary"
    return "step" if re.fullmatch(standing, base) else "stacked"


# Attempts


def finishing_chain(jobs):
    """The last job to finish, preceded by the jobs that made it eligible.

    GitHub creates a job when its `needs` are met, so the creation time of a
    dependent job matches the completion of its last dependency.
    """
    if not jobs:
        return []
    chain = [max(jobs, key=lambda j: when(j["completed_at"]))]
    opened = min(when(j["created_at"]) for j in jobs)
    slack = timedelta(seconds=2)
    while when(chain[0]["created_at"]) > opened + slack:
        created = when(chain[0]["created_at"])
        before = [j for j in jobs if j not in chain
                  and created - 5 * slack <= when(j["completed_at"]) <= created + slack]
        if not before:
            break
        chain.insert(0, max(before, key=lambda j: when(j["completed_at"])))
    return chain


def step_part(name):
    return next((part for part, pattern in STEPS if re.search(pattern, name, re.I)), "run")


def summarize_attempt(attempt, now=None):
    start = attempt["run_started_at"]
    # A partial rerun lists the jobs it did not repeat with their old times.
    fresh = [j for j in attempt["jobs"]
             if not (attempt["run_attempt"] > 1 and j["completed_at"]
                     and when(j["completed_at"]) < when(start))]
    # A job cancelled in the queue has a start time but no runner and no steps.
    ran = [j for j in fresh if (j.get("runner_name") or j["steps"])
           and j["conclusion"] != "skipped"]
    skipped = sum(j["conclusion"] == "skipped" for j in fresh)
    finished = [j for j in ran if j["completed_at"]]
    done = attempt["status"] == "completed"
    snapshot = stamp(now) if now else attempt["updated_at"]
    queued = [{"name": j["name"], "created_at": j["created_at"],
               "seconds": between(j["created_at"], snapshot)}
              for j in fresh if not done and j["status"] == "queued"
              and not j.get("runner_name") and not j["steps"]]
    completed = None
    if done:
        completed = (max((j["completed_at"] for j in finished), key=when)
                     if finished else attempt["updated_at"])

    chain, breakdown = [], None
    if done:
        chain = finishing_chain(finished)
        breakdown = dict.fromkeys(PARTS, 0)
        breakdown["held"] = between(start, min((j["created_at"] for j in fresh), key=when)
                                    if fresh else completed)
        for job in chain:
            breakdown["queue"] += between(job["created_at"], job["started_at"])
            for step in job["steps"]:
                if step.get("started_at") and step.get("completed_at"):
                    breakdown[step_part(step["name"])] += between(step["started_at"],
                                                                  step["completed_at"])
        breakdown["other"] = max(0, between(start, completed) - sum(breakdown.values()))

    return {
        "attempt": attempt["run_attempt"], "started_at": start, "completed_at": completed,
        "status": attempt["status"], "conclusion": attempt["conclusion"],
        "first_job_started_at": min((j["started_at"] for j in ran if j["started_at"]),
                                    key=when, default=None),
        "failed_jobs": [j["name"] for j in ran
                        if j["conclusion"] not in PASSED | {"cancelled", None}],
        "carried_over_jobs": len(attempt["jobs"]) - len(fresh),
        "skipped_jobs": skipped,
        "queued": queued,
        "never_started_jobs": len(fresh) - len(ran) - skipped - len(queued),
        "queue_seconds": sum(between(j["created_at"], j["started_at"])
                             for j in ran if j["started_at"]) + sum(j["seconds"] for j in queued),
        "runner_seconds": sum(between(j["started_at"], j["completed_at"] or snapshot)
                              for j in ran if j["started_at"]),
        "breakdown": breakdown,
        "chain": [job_record(j) for j in chain],
        "jobs": [job_record(j, snapshot) for j in ran],
    }


def job_record(job, snapshot=None):
    record = {key: job[key] for key in
              ("name", "conclusion", "created_at", "started_at", "completed_at")}
    record["labels"] = job.get("labels", [])
    start = job["started_at"]
    end = job["completed_at"] or snapshot
    record["queue_seconds"] = between(job["created_at"], start) if start else None
    record["runner_seconds"] = between(start, end) if start and end else None
    record["steps"] = {s["name"]: between(s["started_at"], s["completed_at"])
                       for s in job["steps"] if s.get("started_at") and s.get("completed_at")
                       and s["conclusion"] != "skipped"}
    return record


# Revisions and pull requests


def latest_attempts(runs, instant):
    """For each workflow, the newest attempt that had started by the instant."""
    latest = {}
    for run in runs:
        for attempt in run["attempts"]:
            started = when(attempt["started_at"])
            if started <= instant and (run["path"] not in latest
                                       or started >= when(latest[run["path"]]["started_at"])):
                latest[run["path"]] = attempt
    return list(latest.values())


def green_instant(runs):
    """The first instant when every workflow of one head had passed."""
    ends = sorted(when(a["completed_at"]) for r in runs for a in r["attempts"]
                  if a["conclusion"] == "success" and a["completed_at"])
    required = {r["path"] for r in runs}
    for instant in ends:
        latest = latest_attempts(runs, instant)
        if len(latest) == len(required) and all(
                a["completed_at"] and when(a["completed_at"]) <= instant
                and a["conclusion"] in PASSED for a in latest):
            return stamp(instant)
    return None


def outcome(runs, green, superseded, closed):
    if green:
        if closed and when(green) > when(closed):
            return "green_after_close"
        if superseded and when(green) >= when(superseded):
            return "green_superseded"
        used = [a for r in runs for a in r["attempts"] if when(a["started_at"]) <= when(green)]
        first = len(used) == len({r["path"] for r in runs})
        return "green_first_attempt" if first else "green_after_rerun"
    final = latest_attempts(runs, datetime.max.replace(tzinfo=timezone.utc))
    results = {a["conclusion"] for a in final}
    if any(a["status"] != "completed" for a in final):
        return "running"
    if results - PASSED - {"cancelled"}:
        return "failed"
    if "cancelled" in results:
        return "cancelled_superseded" if superseded else "cancelled"
    return "skipped"


def active(run, instant, now):
    """Whether a run was open. An earlier attempt of a rerun is not visible here."""
    end = when(run["updated_at"]) if run["status"] == "completed" else now
    return when(run["run_started_at"]) <= instant < end


def load_band(others):
    return "alone" if others == 0 else "1-2 others" if others < 3 else "3+ others"


def tested_sha(run):
    """The workflow names its checkout. Historical PR runs only expose the head."""
    match = re.fullmatch(r"CI (?:pull_request|push) · ([a-f0-9]{40})", run.get("display_title") or "")
    if match:
        return match[1]
    return run["head_sha"] if run.get("event") == "push" else None


def measure(pull, runs, change, kind, everything, now, workflows=()):
    """Measure one pull request from its runs, each with its raw attempts."""
    runs = sorted(({**r, "attempts": [summarize_attempt(a, now) for a in r["attempts"]]}
                   for r in runs), key=lambda r: when(r["created_at"]))
    heads = [list(group) for _, group in groupby(runs, key=lambda r: (r["head_sha"], tested_sha(r)))]
    opened, closed = pull["created_at"], pull["closed_at"]
    # Opening starts a run within seconds. A late first run is of a later push,
    # or of an opening that could not be tested.
    observed = bool(heads) and between(opened, heads[0][0]["created_at"]) <= 120

    revisions = []
    for index, group in enumerate(heads):
        begun = group[0]["created_at"]
        superseded = heads[index + 1][0]["created_at"] if index + 1 < len(heads) else None
        missing = sorted(set(workflows) - {r["path"] for r in group})
        green = None if missing else green_instant(group)
        started = opened if index == 0 and observed else begun
        own = {r["id"] for r in group}
        revisions.append({
            "head_sha": group[0]["head_sha"], "tested_sha": tested_sha(group[0]), "started_at": started,
            "superseded_at": superseded, "green_at": green,
              "missing_workflows": missing,
              "outcome": "missing_workflow" if missing else outcome(group, green, superseded, closed),
            "to_green": between(started, green) if green else None,
            "load": sum(r["id"] not in own and active(r, when(begun), now)
                        for r in everything),
            "runs": [{"id": r["id"], "path": r["path"], "created_at": r["created_at"],
                      "attempts": r["attempts"]} for r in group],
        })

    passed = next((r for r in revisions
                   if r["outcome"] in ("green_first_attempt", "green_after_rerun")), None)
    first = revisions[0] if observed else None
    return {
        "number": pull["number"], "class": change, "kind": kind, "created_at": opened,
        "closed_at": closed, "merged_at": pull["merged_at"],
        "status": "green" if passed else
                  "closed_without_green" if closed else "open_without_green",
        "green_at": passed["green_at"] if passed else None,
        "to_green": between(opened, passed["green_at"]) if passed else None,
        "first_revision_observed": observed,
        "first_revision_to_green": first["to_green"] if first
            and first["outcome"] == "green_first_attempt" else None,
        "runner_seconds": sum(a["runner_seconds"] for r in runs for a in r["attempts"]),
        "revisions": revisions,
    }


# Collection


class Api:
    """Read-only access to one repository."""

    def __init__(self, repository, token):
        self.root = f"https://api.github.com/repos/{repository}"
        self.headers = {"Accept": "application/vnd.github+json",
                        "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "ci-latency"}
        if token:
            self.headers["Authorization"] = f"Bearer {token}"

    def get(self, path, **query):
        url = f"{self.root}/{path}".rstrip("/") + (f"?{urlencode(query)}" if query else "")
        for retry in range(3):
            try:
                with urlopen(Request(url, headers=self.headers), timeout=60) as answer:
                    return json.load(answer)
            except HTTPError as error:
                if error.code < 500 or retry == 2:
                    left = error.headers.get("x-ratelimit-remaining")
                    raise SystemExit(f"GitHub answered {error.code} for {path} "
                                     f"(rate limit remaining: {left})") from error
            except (URLError, TimeoutError) as error:
                if retry == 2:
                    raise SystemExit(f"GitHub did not answer for {path}: {error}") from error
            time.sleep(2 ** retry)


def pages(api, path, key=None, **query):
    page = 1
    while True:
        answer = api.get(path, per_page=100, page=page, **query)
        items = answer[key] if key else answer
        yield from items
        if len(items) < 100:
            return
        page += 1


def fetch_pulls(api, since, until, limit):
    """The newest pull requests opened in the window, and how many more there are."""
    found = []
    for pull in pages(api, "pulls", state="all", sort="created", direction="desc"):
        if when(pull["created_at"]) < since:
            break
        if when(pull["created_at"]) <= until:
            found.append(pull)
    return found[:limit], max(0, len(found) - limit)


def fetch_files(api, number):
    names = []
    for changed in pages(api, f"pulls/{number}/files"):
        names += [changed["filename"], changed.get("previous_filename")]
    return [name for name in names if name]


def fetch_runs(api, since, until):
    window = f"{stamp(since)}..{stamp(until)}"
    first = api.get("actions/runs", created=window, per_page=100, page=1)
    if first["total_count"] > SEARCH_LIMIT and until - since > timedelta(seconds=1):
        middle = since + timedelta(seconds=(until - since).total_seconds() // 2)
        both = (fetch_runs(api, since, middle)
                + fetch_runs(api, middle + timedelta(seconds=1), until))
        return list({run["id"]: run for run in both}.values())
    runs = {run["id"]: run for run in first["workflow_runs"]}
    for page in range(2, math.ceil(first["total_count"] / 100) + 1):
        answer = api.get("actions/runs", created=window, per_page=100, page=page)
        runs.update((run["id"], run) for run in answer["workflow_runs"])
    return list(runs.values())


def fetch_attempts(api, run):
    attempts = []
    for number in range(1, run["run_attempt"] + 1):
        path = f"actions/runs/{run['id']}/attempts/{number}"
        attempts.append({**api.get(path), "jobs": list(pages(api, f"{path}/jobs", key="jobs"))})
    return attempts


def pull_runs(pull, runs, workflows):
    """GitHub empties a run's own list of pull requests when they close, so match
    the head repository, the head branch and the time the pull request was open."""
    repository = (pull["head"]["repo"] or {}).get("id")
    opened = when(pull["created_at"])
    closed = when(pull["closed_at"]) if pull["closed_at"] else None
    return [run for run in runs
            if run["event"] == "pull_request" and run["path"] in workflows
            and not (run.get("display_title") or "").startswith("CI metadata · ")
            and (not run.get("pull_requests")
                 or any(pr["number"] == pull["number"] for pr in run["pull_requests"]))
            and run["head_branch"] == pull["head"]["ref"]
            and repository is not None
            and (run.get("head_repository") or {}).get("id") == repository
            and when(run["created_at"]) >= opened
            and (closed is None or when(run["created_at"]) <= closed)]


def collect(api, repository, since, until, limit, workflows, now):
    default = api.get("")["default_branch"]
    pulls, omitted = fetch_pulls(api, since, until, limit)
    # Runs that began earlier may still have been load at the start.
    runs = fetch_runs(api, since - timedelta(hours=6), now)
    counted = [r for r in runs if r["path"] != OWN_WORKFLOW
               and not r["path"].startswith("dynamic/")]

    kinds = [pull_kind(p["base"]["ref"], p["head"]["ref"], default) for p in pulls]
    owned = [pull_runs(p, runs, workflows) for p in pulls]
    pushed = [r for r in runs if r["event"] == "push" and r["head_branch"] == default
              and r["path"] in workflows and since <= when(r["created_at"]) <= until]

    def change(pull, kind):
        return "full" if kind == "integration" else classify(fetch_files(api, pull["number"]))

    # The requests are independent. GitHub's secondary limits allow this many.
    needed = {r["id"]: r for r in [*pushed, *(r for own in owned for r in own)]}
    with ThreadPoolExecutor(8) as pool:
        changes = pool.map(change, pulls, kinds)
        attempts = pool.map(lambda run: fetch_attempts(api, run), needed.values())
        full = {ident: {**run, "attempts": got}
                for (ident, run), got in zip(needed.items(), attempts)}
        measured = [measure(pull, [full[r["id"]] for r in own], change, kind, counted, now, workflows)
                    for pull, own, change, kind in zip(pulls, owned, changes, kinds)]

    pushes = [measure({"number": None, "created_at": min(run["created_at"] for run in group),
                       "closed_at": None, "merged_at": None},
                      [full[run["id"]] for run in group], "full", "push", counted, now, workflows)
              for _, group in grouped(pushed, lambda run: (run["head_sha"],))]

    return {"schema": 1, "repository": repository, "generated_at": stamp(now),
            "since": stamp(since), "until": stamp(until), "workflows": workflows,
            "targets": TARGETS, "omitted_pulls": omitted, "pulls": measured, "pushes": pushes}


# Report


def stats(values):
    """The median, and the nearest-rank p90, which is always an observed value."""
    values = sorted(values)
    if not values:
        return {"n": 0, "median": None, "p90": None}
    return {"n": len(values), "median": statistics.median(values),
            "p90": values[math.ceil(0.9 * len(values)) - 1]}


def duration(seconds):
    if seconds is None:
        return "–"
    seconds = round(seconds)
    if seconds < 60:
        return f"{seconds}s"
    if seconds < 3600:
        return f"{seconds // 60}m{seconds % 60:02}s"
    return f"{seconds // 3600}h{seconds % 3600 // 60:02}m"


def plain(text):
    """Job names come from the measured revision, so they may hold any markup."""
    return re.sub(r"[^\w .,()/+:-]", "?", text)[:80]


def table(heads, rows):
    lines = ["| " + " | ".join(heads) + " |", "|" + " --- |" * len(heads)]
    return lines + ["| " + " | ".join(map(str, row)) + " |" for row in rows] + [""]


def grouped(items, key):
    order = lambda item: tuple(
        list(TARGETS).index(k) if k in TARGETS else KINDS.index(k) if k in KINDS else k
        for k in key(item))
    return [(k, list(group)) for k, group in groupby(sorted(items, key=order), key=key)]


def timing(values, change):
    got = stats(values)
    within = sum(v < TARGETS[change] for v in values)
    return [duration(got["median"]), duration(got["p90"]), duration(TARGETS[change]),
            f"{within}/{got['n']}"]


def finishing_attempt(revision):
    """The attempt whose completion made the revision green."""
    return next(a for r in revision["runs"] for a in r["attempts"]
                if a["completed_at"] == revision["green_at"])


def render(report):
    everything = report["pulls"] + report["pushes"]
    by_class = lambda p: (p["class"], p["kind"])
    lines = ["# CI latency", "",
             f"Pull requests opened from {report['since']} to {report['until']}, "
             f"read at {report['generated_at']}. "
             f"Workflows: {', '.join(plain(w) for w in report['workflows'])}.", ""]
    if report["omitted_pulls"]:
        lines += [f"**{report['omitted_pulls']} older pull requests in the window were "
                  "left out by the limit.**", ""]

    lines += ["## Opening to green", "",
              "Percentiles cover only the ones that reached green. With fewer than ten, "
              "p90 is the slowest.", ""]
    rows = []
    for (change, kind), items in grouped(everything, by_class):
        count = lambda status: sum(p["status"] == status for p in items)
        rows.append([change, kind, len(items), count("green"), count("open_without_green"),
                     count("closed_without_green"),
                     *timing([p["to_green"] for p in items if p["to_green"] is not None], change)])
    lines += table(["Class", "Kind", "Opened", "Green", "Open, not green", "Closed, not green",
                    "Median", "p90", "Target", "Within"], rows)

    lines += ["## Successful first revisions", "",
              "The first head passed on its first attempt while it was current. Load is the "
              "number of other workflow runs open when its run was created.", ""]
    observed = [(p, p["revisions"][0]) for p in everything if p["first_revision_observed"]]
    rows = []
    for (change, kind, band), items in grouped(
            observed, lambda i: (*by_class(i[0]), load_band(i[1]["load"]))):
        good = [p["first_revision_to_green"] for p, _ in items
                if p["first_revision_to_green"] is not None]
        rows.append([change, kind, band, len(items), len(good), *timing(good, change)])
    lines += table(["Class", "Kind", "Load", "First revisions", "Passed", "Median", "p90",
                    "Target", "Within"], rows)

    lines += ["## Where the finishing chain spent its time", "",
              "Medians over revisions green on the first attempt. `held` is the wait before "
              "GitHub created any job, such as for a concurrency group. `run` includes any "
              "compilation inside a test step.", ""]
    good = [(p, finishing_attempt(r)["breakdown"]) for p in everything for r in p["revisions"]
            if r["outcome"] == "green_first_attempt"]
    lines += table(["Class", "Kind", "n", *PARTS], [
        [*key, len(items), *(duration(statistics.median(b[part] for _, b in items))
                             for part in PARTS)]
        for key, items in grouped(good, lambda i: by_class(i[0]))])

    lines += ["## Revision outcomes", ""]
    lines += table(["Outcome", "Revisions", "Median to green", "Runner time"], [
        [name, len(items),
         duration(stats([r["to_green"] for r in items if r["to_green"] is not None])["median"]),
         duration(sum(a["runner_seconds"] for r in items for run in r["runs"]
                      for a in run["attempts"]))]
        for (name,), items in grouped([r for p in everything for r in p["revisions"]],
                                      lambda r: (r["outcome"],))])

    lines += ["## Queue and execution on each latest revision", "",
              "Job time is summed across attempts and parallel runners. Queue includes jobs "
              "still waiting. Execution includes setup, compilation and tests. These totals "
              "can exceed wall time. Skips and jobs cancelled before assignment are excluded.", ""]
    timings = []
    for item in everything:
        if not item["revisions"]:
            continue
        attempts = [a for run in item["revisions"][-1]["runs"] for a in run["attempts"]]
        waits = [j["queue_seconds"] for a in attempts for j in a["jobs"]
                 if j["queue_seconds"] is not None]
        pending = [j["seconds"] for a in attempts for j in a["queued"]]
        timings.append([str(item["number"] or "push"), len(waits), len(pending),
                        duration(max(waits + pending, default=None)),
                        duration(sum(a["queue_seconds"] for a in attempts)),
                        duration(sum(a["runner_seconds"] for a in attempts))])
    lines += table(["PR or push", "Started", "Waiting", "Longest wait", "Total queue", "Execution"],
                   timings)
    waiting = [[str(item["number"] or "push"), plain(job["name"]), duration(job["seconds"])]
               for item in everything if item["revisions"]
               for run in item["revisions"][-1]["runs"]
               for job in run["attempts"][-1].get("queued", [])]
    if waiting:
        lines += ["## Waiting for a runner on the latest revision", ""]
        lines += table(["PR or push", "Job", "Time queued so far"], waiting)
    lines += ["## Each pull request and push", ""]
    rows = []
    for item in everything:
        last = item["revisions"][-1] if item["revisions"] else None
        chain = next((a["chain"] for r in reversed(last["runs"])
                      for a in reversed(r["attempts"]) if a["chain"]), []) if last else []
        label = (f"[#{item['number']}](https://github.com/{report['repository']}"
                 f"/pull/{item['number']})" if item["number"] else
                 f"`{last['head_sha'][:9]}`" if last else "–")
        rows.append([label, item["class"], item["kind"], item["status"],
                     duration(item["to_green"]), len(item["revisions"]),
                     last["outcome"] if last else "no runs", duration(item["runner_seconds"]),
                     plain(chain[-1]["name"]) if chain else "–"])
    lines += table(["Pull request", "Class", "Kind", "Status", "To green", "Revisions",
                    "Last outcome", "Runner time", "Last job to finish"], rows)
    return "\n".join(lines)


def instant(text):
    value = datetime.fromisoformat(text.replace("Z", "+00:00"))
    return value if value.tzinfo else value.replace(tzinfo=timezone.utc)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", default=os.environ.get("GITHUB_REPOSITORY"))
    parser.add_argument("--days", type=float, default=7, help="window length without --since")
    parser.add_argument("--since", type=instant, help="UTC date or time, such as 2026-12-28")
    parser.add_argument("--until", type=instant)
    parser.add_argument("--limit", type=int, default=60, help="newest pull requests to measure")
    parser.add_argument("--workflow", action="append",
                        help="path of a workflow that must pass; repeat for more")
    parser.add_argument("--markdown", help="file for the report")
    parser.add_argument("--json", help="file for the measurements")
    options = parser.parse_args()
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", options.repo or ""):
        parser.error("--repo owner/name is required")
    now = datetime.now(timezone.utc).replace(microsecond=0)
    until = min(options.until or now, now)
    since = options.since or until - timedelta(days=options.days)
    if since >= until or options.limit < 1:
        parser.error("the window and the limit must be positive")

    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    report = collect(Api(options.repo, token), options.repo, since, until, options.limit,
                     options.workflow or [".github/workflows/ci.yml"], now)
    if options.json:
        with open(options.json, "w", encoding="utf-8", newline="\n") as file:
            json.dump(report, file, indent=1)
    if options.markdown:
        with open(options.markdown, "w", encoding="utf-8", newline="\n") as file:
            file.write(render(report))
    else:
        sys.stdout.reconfigure(encoding="utf-8")
        print(render(report))


if __name__ == "__main__":
    main()

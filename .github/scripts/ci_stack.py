"""Resolve the role of the checked PR using read-only GitHub metadata."""

from http.client import HTTPException
import json
import os
from pathlib import Path
import re
from urllib.request import Request, urlopen

from ci_latency import pull_kind


class StackError(ValueError):
    """A fixed diagnostic safe to include in the Actions summary."""


def role(env, get):
    """Only defer integration to an unambiguous tip containing this head."""
    repo = env["GITHUB_REPOSITORY"]
    number = int(env["PR_NUMBER"])
    # A single snapshot avoids stitching together pages while the stack moves.
    pulls = get("pulls?state=open&per_page=100")
    if not isinstance(pulls, list) or len(pulls) >= 100:
        raise StackError("incomplete snapshot")
    local = [pr for pr in pulls if pr["head"]["repo"] and
             pr["head"]["repo"]["full_name"] == repo and pr["base"]["repo"]["full_name"] == repo]
    matches = [pr for pr in local if pr["number"] == number]
    if len(matches) != 1:
        raise StackError("PR missing or duplicated in snapshot")
    current = matches[0]
    # Compare the API snapshot to the PR event's branch, not the synthetic
    # merge ref GitHub can use as the checkout base of a native stack.
    if (current["head"]["sha"], current["base"]["sha"], current["base"]["ref"]) != (
            env["HEAD_SHA"], env["BASE_SHA"], env["PR_BASE_REF"]):
        raise StackError("stale PR")

    # A standing milestone PR integrates independent steps. It must not
    # delegate its checks to a step, or turn every step into a stack tip.
    kind = pull_kind(current["base"]["ref"], current["head"]["ref"], "main")
    if kind == "integration":
        return "standalone", "standing milestone checks"
    if kind == "stacked":
        parents = [pr for pr in local if pr["head"]["ref"] == current["base"]["ref"]]
        if len(parents) != 1:
            raise StackError("missing or ambiguous parent")
        parent = parents[0]
        if parent["head"]["sha"] != current["base"]["sha"]:
            raise StackError("stale parent")

    tip = current
    seen = set()
    while True:
        branch = tip["head"]["ref"]
        if branch in seen or sum(pr["head"]["ref"] == branch for pr in local) != 1:
            raise StackError("ambiguous branch")
        seen.add(branch)
        children = [pr for pr in local if pr["base"]["ref"] == branch]
        if not children:
            break
        if len(children) != 1:
            raise StackError("multiple children")
        child = children[0]
        if child["base"]["sha"] != tip["head"]["sha"]:
            raise StackError("stale base")
        tip = child

    if tip == current:
        if kind != "stacked":
            return "standalone", "ordinary affected checks"
        return "tip", "full integration on the last PR"

    head, end = current["head"]["sha"], tip["head"]["sha"]
    if not all(re.fullmatch("[0-9a-f]{40}", sha) for sha in (head, end)):
        raise StackError("invalid revision")
    comparison = get(f"compare/{head}...{end}?per_page=1")
    if comparison["status"] != "ahead" or comparison["merge_base_commit"]["sha"] != head:
        raise StackError("tip needs a restack")
    return "lower", f"full integration at #{int(tip['number'])} (`{end}`)"


def resolve(env, get):
    if env["GITHUB_EVENT_NAME"] != "pull_request":
        return "full", "integrated revision"
    try:
        return role(env, get)
    except StackError as error:
        # Only surface planner constants, never raw API content.
        return "full", f"stack validation failed ({error})"
    except (KeyError, ValueError, TypeError, HTTPException, OSError) as error:
        return "full", f"stack unavailable or ambiguous ({type(error).__name__})"


def main():
    def get(path):
        url = f"{os.environ['GITHUB_API_URL']}/repos/{os.environ['GITHUB_REPOSITORY']}/{path}"
        request = Request(url, headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"]})
        with urlopen(request, timeout=10) as response:
            return json.load(response)

    role_name, reason = resolve(os.environ, get)
    message = f"PR stack **{role_name}** — {reason}."
    print(message)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as summary:
        print(message, file=summary)
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        print(f"role={role_name}", file=output)


if __name__ == "__main__":
    main()

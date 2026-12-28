"""Synthetic tests of ci_latency.py. They use no network and no toolchain.

Run with: python3 .github/scripts/test_ci_latency.py
"""

from datetime import datetime, timedelta, timezone
import unittest

import ci_latency as ci

BASE = datetime(2026, 12, 28, tzinfo=timezone.utc)
CI = ".github/workflows/ci.yml"


def at(seconds):
    return (BASE + timedelta(seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%SZ")


def step(name, start, end, conclusion="success"):
    return {"name": name, "started_at": at(start), "completed_at": at(end),
            "conclusion": conclusion}


def job(name, created, start, end, conclusion="success", steps=None, ran=True):
    if steps is None:
        steps = [step("Tests", start, end)] if ran and end is not None else []
    return {"name": name, "created_at": at(created), "started_at": at(start),
            "completed_at": None if end is None else at(end), "conclusion": conclusion,
            "status": "completed" if end is not None else "in_progress",
            "runner_name": "GitHub Actions 1" if ran else "", "labels": ["ubuntu"],
            "steps": steps}


def attempt(number, start, jobs, conclusion="success", status="completed", created=None):
    ends = [ci.when(j["completed_at"]) for j in jobs if j["completed_at"]]
    updated = max(ends).strftime("%Y-%m-%dT%H:%M:%SZ") if ends else at(start)
    return {"run_attempt": number, "created_at": at(start if created is None else created),
            "run_started_at": at(start), "updated_at": updated, "status": status,
            "conclusion": conclusion, "jobs": jobs}


def run(ident, sha, attempts, path=CI, **fields):
    first, last = attempts[0], attempts[-1]
    return {"id": ident, "head_sha": sha, "path": path, "event": "pull_request",
            "head_branch": "topic", "head_repository": {"id": 7},
            "created_at": first["created_at"], "run_started_at": last["run_started_at"],
            "updated_at": last["updated_at"], "run_attempt": last["run_attempt"],
            "status": last["status"], "conclusion": last["conclusion"],
            "attempts": attempts, **fields}


def simple(ident, sha, start, end, conclusion="success", **fields):
    jobs = [job("test", start, start + 5, end, conclusion)]
    return run(ident, sha, [attempt(1, start, jobs, conclusion)], **fields)


def pull(created=0, closed=None, **fields):
    return {"number": 1, "created_at": at(created), "state": "closed" if closed else "open",
            "closed_at": None if closed is None else at(closed), "merged_at": None,
            "base": {"ref": "main"}, "head": {"ref": "topic", "repo": {"id": 7}}, **fields}


def measure(runs, pr=None, everything=()):
    return ci.measure(pr or pull(), runs, "test", "ordinary", list(everything) or runs,
                      BASE + timedelta(days=1))


class Classes(unittest.TestCase):
    def check(self, expected, *files):
        self.assertEqual(ci.classify(files), expected)

    def test_unread_prose_is_docs(self):
        self.check("docs", "docs/roadmap/scratchpad/ci.md", "AGENTS.md",
                   "docs/roadmap/v0.0.4/evidence/a.txt",
                   "docs/roadmap/scratchpad/study/run.py")

    def test_prose_a_test_reads_is_not_unrelated_docs(self):
        self.check("test", "docs/spec/05-tooling.md")
        self.check("test", "docs/manual/tooling.md", "docs/index.md")

    def test_tests_and_fixtures(self):
        self.check("test", "crates/vibra-types/tests/it/a.rs", "conformance/cases/a.vib",
                   "examples/hello/a.vib", "docs/index.md")

    def test_one_leaf_crate_is_isolated(self):
        self.check("isolated", "crates/vibra-codegen/src/a.rs", "crates/vibra-types/tests/a.rs")

    def test_two_leaf_crates_are_shared(self):
        self.check("shared", "crates/vibra-codegen/src/a.rs", "crates/vibra-cli/src/a.rs")

    def test_a_crate_others_build_on_is_shared(self):
        self.check("shared", "crates/vibra-ir/src/a.rs")
        self.check("shared", "stdlib/src/a.vib")
        self.check("shared", "Cargo.lock")

    def test_infrastructure_unknown_and_empty_need_everything(self):
        self.check("full", "docs/index.md", ".github/workflows/ci.yml")
        self.check("full", "mystery.bin")
        self.check("full")

    def test_kinds_separate_integration_and_stacked_pulls(self):
        self.assertEqual(ci.pull_kind("main", "v0.0.3/m3", "main"), "integration")
        self.assertEqual(ci.pull_kind("v0.0.3/m3", "v003-m3/08", "main"), "step")
        self.assertEqual(ci.pull_kind("v003-m3/08", "v003-m3/09", "main"), "stacked")
        self.assertEqual(ci.pull_kind("main", "fix", "main"), "ordinary")


class Statistics(unittest.TestCase):
    def test_p90_is_an_observed_value(self):
        self.assertEqual(ci.stats(range(1, 11)), {"n": 10, "median": 5.5, "p90": 9})
        self.assertEqual(ci.stats([4]), {"n": 1, "median": 4, "p90": 4})
        self.assertEqual(ci.stats([]), {"n": 0, "median": None, "p90": None})


class Attempts(unittest.TestCase):
    def test_concurrency_wait_is_apart_from_the_runner_queue(self):
        got = ci.summarize_attempt(attempt(1, 0, [job("a", 3400, 3407, 3500)]))
        self.assertEqual(got["breakdown"]["held"], 3400)
        self.assertEqual(got["breakdown"]["queue"], 7)
        self.assertEqual(got["completed_at"], at(3500))

    def test_a_rerun_does_not_count_carried_over_jobs_again(self):
        old = job("lint", 1002, 10, 60)
        got = ci.summarize_attempt(attempt(3, 1000, [old, job("macos", 1002, 1100, 1200)]))
        self.assertEqual(got["runner_seconds"], 100)
        self.assertEqual([j["name"] for j in got["jobs"]], ["macos"])
        self.assertEqual(got["carried_over_jobs"], 1)

    def test_a_job_cancelled_in_the_queue_used_no_runner(self):
        got = ci.summarize_attempt(attempt(1, 0, [job("macos", 2, 2, 900, "cancelled", ran=False),
                                                  job("test", 2, 4, 50, "failure")], "cancelled"))
        self.assertEqual(got["runner_seconds"], 46)
        self.assertEqual(got["queue_seconds"], 2)
        self.assertEqual(got["never_started_jobs"], 1)
        self.assertEqual(got["failed_jobs"], ["test"])

    def test_current_wait_separates_work_with_no_runner_from_skips_and_execution(self):
        waiting = {**job("lint", 5, 5, None, None, ran=False), "status": "queued"}
        live = attempt(1, 2, [waiting, job("test", 4, 10, None, None),
                              job("macos", 3, 3, 3, "skipped", ran=False)], None, "in_progress")
        got = ci.summarize_attempt(live, BASE + timedelta(seconds=70))
        self.assertEqual(got["queued"], [{"name": "lint", "created_at": at(5), "seconds": 65}])
        self.assertEqual(got["runner_seconds"], 60)
        self.assertEqual(got["queue_seconds"], 71)
        self.assertEqual(got["jobs"][0]["queue_seconds"], 6)
        self.assertEqual(got["jobs"][0]["runner_seconds"], 60)
        self.assertEqual(got["never_started_jobs"], 0)

    def test_the_finishing_chain_follows_job_eligibility(self):
        got = ci.summarize_attempt(attempt(1, 0, [
            job("package", 1, 5, 100), job("lint", 1, 5, 90), job("install", 100, 102, 150),
            job("standalone", 150, 810, 817)]))
        self.assertEqual([j["name"] for j in got["chain"]], ["package", "install", "standalone"])
        self.assertEqual(got["breakdown"]["queue"], 4 + 2 + 660)

    def test_the_breakdown_accounts_for_the_whole_attempt(self):
        steps = [step("Set up job", 10, 12), step("Run Swatinem/rust-cache@v2", 12, 20),
                 step("Runtime archive, system profile", 20, 40), step("Tests", 40, 90),
                 step("Run actions/upload-artifact@v4", 90, 95),
                 step("Post Run Swatinem/rust-cache@v2", 95, 97)]
        got = ci.summarize_attempt(attempt(1, 0, [job("t", 3, 10, 100, steps=steps)]))
        self.assertEqual(got["breakdown"], {"held": 3, "queue": 7, "setup": 2, "cache": 10,
                                            "artifacts": 5, "build": 20, "run": 50, "other": 3})
        self.assertEqual(sum(got["breakdown"].values()), 100)

    def test_unnamed_setup_steps_are_setup(self):
        self.assertEqual([ci.step_part(n) for n in ("Run rustup toolchain install",
                                                    "Run cargo fetch --locked", "Run the corpus")],
                         ["setup", "setup", "run"])

    def test_a_job_skipped_by_scope_did_not_fail_to_start(self):
        got = ci.summarize_attempt(attempt(1, 0, [
            job("plan", 1, 5, 20), job("lint", 20, 20, 20, "skipped", ran=False)]))
        self.assertEqual((got["never_started_jobs"], got["skipped_jobs"]), (0, 1))


class Pulls(unittest.TestCase):
    def outcomes(self, record):
        return [r["outcome"] for r in record["revisions"]]

    def test_a_successful_first_revision_counts_from_the_opening(self):
        got = measure([simple(1, "a", 4, 300)])
        self.assertEqual((got["status"], got["to_green"], got["first_revision_to_green"]),
                         ("green", 300, 300))
        self.assertEqual(self.outcomes(got), ["green_first_attempt"])

    def test_a_rerun_keeps_the_elapsed_time_and_is_no_first_success(self):
        rerun = run(1, "a", [attempt(1, 4, [job("t", 4, 5, 100, "failure")], "failure"),
                             attempt(2, 900, [job("t", 901, 905, 1000)])])
        got = measure([rerun])
        self.assertEqual(self.outcomes(got), ["green_after_rerun"])
        self.assertEqual(got["to_green"], 1000)
        self.assertIsNone(got["first_revision_to_green"])
        self.assertEqual(got["runner_seconds"], 95 + 95)

    def test_a_rerun_after_green_does_not_move_the_green_instant(self):
        rerun = run(1, "a", [attempt(1, 4, [job("t", 4, 5, 100)]),
                             attempt(2, 900, [job("t", 901, 905, 1000, "failure")], "failure")])
        got = measure([rerun])
        self.assertEqual((got["to_green"], got["first_revision_to_green"]), (100, 100))

    def test_a_cancelled_superseded_revision_precedes_the_green_one(self):
        got = measure([simple(1, "a", 4, 210, "cancelled"), simple(2, "b", 200, 500)])
        self.assertEqual(self.outcomes(got), ["cancelled_superseded", "green_first_attempt"])
        self.assertEqual(got["to_green"], 500)
        self.assertEqual(got["revisions"][1]["to_green"], 300)
        self.assertIsNone(got["first_revision_to_green"])

    def test_green_of_a_replaced_head_is_not_green_for_the_pull(self):
        got = measure([simple(1, "a", 4, 300), simple(2, "b", 200, 500, "failure")])
        self.assertEqual(self.outcomes(got), ["green_superseded", "failed"])
        self.assertEqual((got["status"], got["to_green"]), ("open_without_green", None))

    def test_green_after_the_pull_closed_does_not_count(self):
        got = measure([simple(1, "a", 4, 300)], pull(closed=100))
        self.assertEqual(self.outcomes(got), ["green_after_close"])
        self.assertEqual(got["status"], "closed_without_green")

    def test_cancelled_without_a_newer_head_is_its_own_outcome(self):
        self.assertEqual(self.outcomes(measure([simple(1, "a", 4, 210, "cancelled")])),
                         ["cancelled"])

    def test_every_workflow_of_the_head_must_be_green(self):
        got = measure([simple(1, "a", 4, 100), simple(2, "a", 5, 400, path="docs.yml")])
        self.assertEqual(got["to_green"], 400)
        got = measure([simple(1, "a", 4, 100), simple(2, "a", 5, 90, "failure", path="docs.yml")])
        self.assertEqual(self.outcomes(got), ["failed"])

    def test_late_and_missing_required_workflows_cannot_produce_early_green(self):
        first = simple(1, "a", 4, 10)
        second = simple(2, "a", 20, 40, path="docs.yml")
        self.assertEqual(measure([first, second])["to_green"], 40)
        got = ci.measure(pull(), [first], "test", "ordinary", [first], BASE,
                         [CI, "docs.yml"])
        self.assertIsNone(got["to_green"])
        self.assertEqual(self.outcomes(got), ["missing_workflow"])
        self.assertEqual(got["revisions"][0]["missing_workflows"], ["docs.yml"])

    def test_same_head_against_a_new_base_is_a_new_revision(self):
        title = "CI pull_request · "
        got = measure([simple(1, "a", 4, 100, display_title=title + "b" * 40),
                       simple(2, "a", 50, 130, display_title=title + "c" * 40)])
        self.assertEqual(self.outcomes(got), ["green_superseded", "green_first_attempt"])
        self.assertEqual(got["to_green"], 130)
        self.assertEqual(got["revisions"][1]["tested_sha"], "c" * 40)
        self.assertIsNone(ci.tested_sha(simple(1, "a", 4, 100)))

    def test_a_skipped_workflow_alone_is_not_green(self):
        got = measure([simple(1, "a", 4, 100, "skipped")])
        self.assertEqual(self.outcomes(got), ["skipped"])

    def test_a_running_check_is_reported_as_running(self):
        live = run(1, "a", [attempt(1, 4, [job("t", 4, 5, None, None)], None, "in_progress")])
        self.assertEqual(self.outcomes(measure([live])), ["running"])

    def test_no_first_revision_is_claimed_when_the_opening_has_no_run(self):
        got = measure([simple(1, "a", 1000, 1300)])
        self.assertEqual(got["to_green"], 1300)
        self.assertFalse(got["first_revision_observed"])
        self.assertIsNone(got["first_revision_to_green"])
        self.assertEqual(got["revisions"][0]["to_green"], 300)

    def test_no_runs(self):
        self.assertEqual(measure([])["status"], "open_without_green")

    def test_load_counts_other_runs_active_at_the_start(self):
        mine = simple(1, "a", 100, 400)
        others = [simple(2, "x", 0, 150), simple(3, "y", 0, 50), simple(4, "z", 200, 300)]
        got = measure([mine], everything=[mine, *others])
        self.assertEqual(got["revisions"][0]["load"], 1)
        self.assertEqual([ci.load_band(n) for n in (0, 1, 2, 3)],
                         ["alone", "1-2 others", "1-2 others", "3+ others"])


class FakeApi:
    """Answers from fixed pages and records each request."""

    def __init__(self, answers):
        self.answers, self.calls = answers, []

    def get(self, path, **query):
        self.calls.append((path, query))
        answer = self.answers[path]
        return answer(query) if callable(answer) else answer


class Collection(unittest.TestCase):
    def test_runs_belong_to_a_pull_by_repository_branch_and_time(self):
        runs = [simple(1, "a", 4, 300), simple(2, "b", 5, 9, head_branch="other"),
                simple(3, "c", 5, 9, head_repository={"id": 8}),
                simple(4, "d", 5000, 5009), simple(5, "e", 6, 9, event="push"),
                simple(6, "f", 6, 9, path="probe.yml"),
                simple(7, "a", 7, 9, display_title="CI metadata · " + "a" * 40)]
        got = ci.pull_runs(pull(closed=1000), runs, [CI])
        self.assertEqual([r["id"] for r in got], [1])

    def test_a_window_over_the_search_limit_is_split(self):
        runs = [simple(n, "a", n, n + 9) for n in range(1500)]

        def answer(query):
            low, high = map(ci.when, query["created"].split(".."))
            hits = [r for r in runs if low <= ci.when(r["created_at"]) <= high]
            first = (query["page"] - 1) * 100
            return {"total_count": len(hits), "workflow_runs": hits[:1000][first:first + 100]}

        api = FakeApi({"actions/runs": answer})
        got = ci.fetch_runs(api, BASE, BASE + timedelta(seconds=2000))
        self.assertEqual(sorted(r["id"] for r in got), list(range(1500)))

    def test_attempts_are_all_fetched(self):
        jobs = {"total_count": 1, "jobs": [job("t", 0, 1, 2)]}
        meta = attempt(1, 0, [])
        api = FakeApi({f"actions/runs/9/attempts/{n}{tail}": body for n in (1, 2)
                       for tail, body in (("", {**meta, "run_attempt": n}), ("/jobs", jobs))})
        got = ci.fetch_attempts(api, {"id": 9, "run_attempt": 2})
        self.assertEqual([(a["run_attempt"], len(a["jobs"])) for a in got], [(1, 1), (2, 1)])

    def test_the_window_and_limit_select_pulls_and_report_the_rest(self):
        pulls = [pull(created=n, number=n) for n in (50, 40, 30, 20, 5)]
        api = FakeApi({"pulls": pulls})
        got, omitted = ci.fetch_pulls(api, BASE + timedelta(seconds=10),
                                      BASE + timedelta(seconds=45), 2)
        self.assertEqual(([p["number"] for p in got], omitted), ([40, 30], 1))

    def test_a_rename_contributes_both_paths(self):
        api = FakeApi({"pulls/1/files": [{"filename": "docs/a.md",
                                          "previous_filename": "crates/vibra-ir/src/a.rs"}]})
        self.assertEqual(ci.classify(ci.fetch_files(api, 1)), "shared")

    def test_collection_joins_pulls_files_runs_and_pushes(self):
        listed = [simple(1, "a", 4, 100), simple(2, "b", 60, 300),
                  simple(3, "m", 70, 200, event="push", head_branch="main"),
                  simple(4, "x", 50, 400, path="dynamic/copilot"),
                  simple(5, "x", 50, 400, path=ci.OWN_WORKFLOW)]
        listed[1]["head_branch"] = "other"
        answers = {"": {"default_branch": "main"},
                   "pulls": [pull(created=59, number=2, head={"ref": "other", "repo": {"id": 7}}),
                             pull(created=1, number=1)],
                   "pulls/1/files": [{"filename": "docs/index.md"}],
                   "pulls/2/files": [{"filename": "stdlib/src/a.vib"}],
                   "actions/runs": {"total_count": 5, "workflow_runs": listed}}
        for one in listed[:3]:
            path = f"actions/runs/{one['id']}/attempts/1"
            answers[path] = one["attempts"][0]
            answers[f"{path}/jobs"] = {"jobs": one["attempts"][0]["jobs"]}
        got = ci.collect(FakeApi(answers), "o/r", BASE, BASE + timedelta(seconds=500), 9, [CI],
                         BASE + timedelta(seconds=500))
        self.assertEqual([(p["number"], p["class"], p["to_green"]) for p in got["pulls"]],
                         [(2, "shared", 241), (1, "docs", 99)])
        self.assertEqual([p["to_green"] for p in got["pushes"]], [130])
        # Runs 1 and 2 are load for the push. The reviewer and this report are not.
        self.assertEqual(got["pushes"][0]["revisions"][0]["load"], 2)
        self.assertIn("| docs | ordinary | 1 | 1 |", ci.render(got))

    def test_push_groups_required_workflows_by_revision(self):
        def push(ident, sha, start, end, path):
            return simple(ident, sha, start, end, event="push", head_branch="main", path=path)

        runs = [push(1, "a", 4, 30, CI), push(2, "b", 8, 50, CI),
                push(3, "a", 40, 70, "docs.yml")]
        answers = {"": {"default_branch": "main"}, "pulls": [],
                   "actions/runs": {"total_count": 3, "workflow_runs": runs}}
        for one in runs:
            path = f"actions/runs/{one['id']}/attempts/1"
            answers[path] = one["attempts"][0]
            answers[f"{path}/jobs"] = {"jobs": one["attempts"][0]["jobs"]}
        end = BASE + timedelta(seconds=90)
        got = ci.collect(FakeApi(answers), "o/r", BASE, end, 10, [CI, "docs.yml"], end)
        self.assertEqual([p["to_green"] for p in got["pushes"]], [66, None])


class Report(unittest.TestCase):
    def report(self, *pulls):
        return {"repository": "o/r", "generated_at": at(0), "since": at(0), "until": at(9),
                "workflows": [CI], "omitted_pulls": 0, "pulls": list(pulls), "pushes": []}

    def test_targets_are_counted_and_missing_green_stays_visible(self):
        red = measure([simple(1, "a", 4, 90, "failure")])
        text = ci.render(self.report(measure([simple(1, "a", 4, 100)]),
                                     measure([simple(1, "a", 4, 300)]), red))
        self.assertIn("| test | ordinary | 3 | 2 | 1 | 0 | 3m20s | 5m00s | 3m00s | 1/2 |", text)

    def test_names_from_a_pull_cannot_inject_markup(self):
        name = "x|y\n::error::<img src=a> [l](http://e) @team `z`"
        text = ci.render(self.report(measure([run(1, "a", [
            attempt(1, 4, [job(name, 4, 5, 100)])])])))
        for bad in ("x|y", "<img", "[l](", "\n::error", "@team"):
            self.assertNotIn(bad, text)

    def test_parallel_wait_and_execution_are_reported_separately(self):
        jobs = [job("one", 4, 24, 34), job("two", 4, 64, 74)]
        text = ci.render(self.report(measure([run(1, "a", [attempt(1, 4, jobs)])])))
        self.assertIn("| 2 | 0 | 1m00s | 1m20s | 20s |", text)

    def test_durations(self):
        self.assertEqual([ci.duration(n) for n in (None, 0, 59, 61, 3725)],
                         ["–", "0s", "59s", "1m01s", "1h02m"])


if __name__ == "__main__":
    unittest.main()

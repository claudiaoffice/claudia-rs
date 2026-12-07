"""What every end-to-end test shares: running a part of them (PROC-83, PROC-92), and a clock on every test (PROC-92).

CI runs the tests in **blocks** side by side, each about ten minutes, grouped by risk (``blocks.py``):
``CLAUDIA_E2E_BLOCK=charts-kinds`` keeps that block's files (``./run-e2e.sh specs --block charts-kinds``). A test file
that no block names is refused while a block is chosen, so a new file cannot slip out of CI unnoticed.

``CLAUDIA_E2E_SHARD=2/3`` keeps the second of three shards (``--shard 2/3``), on its own or within a block. A file
stays whole, in one shard; the files are dealt out largest first, each to the shard that has the fewest tests so far.
Both run after ``-m`` and the Firefox filter of ``specs/conftest.py`` have taken out what this run does not run:
before PROC-92 the shards counted those too, and Firefox's two shards took 60+ and 28 minutes.

The clock (``CLAUDIA_E2E_CLOCK=1``, which ``./run-e2e.sh`` sets): a line per test with the time of day, the minutes
since the run began, the seconds the test took and how it ended; a heading and a total per file; and at the end the
files and tests that took longest. On GitHub Actions each file's lines fold into a group, and the times of the files go
to the job's summary page. ``CLAUDIA_E2E_TIMINGS`` names a file that gets one JSON line per test as it ends, so a job
that is cancelled at its time limit still says what ran and how long it took.
"""

from __future__ import annotations

import json
import os
import sys
import time
from collections import Counter
from collections.abc import Mapping
from datetime import datetime
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))  # blocks.py, also when this file is loaded on its own
from blocks import BY_NAME, block_of  # noqa: E402

SHARD = "CLAUDIA_E2E_SHARD"
BLOCK = "CLAUDIA_E2E_BLOCK"
TIMINGS = "CLAUDIA_E2E_TIMINGS"
CLOCK = "CLAUDIA_E2E_CLOCK"
HERE = Path(__file__).resolve().parent


def shard_spec(text: str) -> tuple[int, int]:
    """``"2/3"`` as ``(2, 3)``; raises ``ValueError`` for anything else."""
    number, _, of = text.partition("/")
    which, count = int(number), int(of)
    if not 1 <= which <= count:
        raise ValueError(f"{SHARD} must be k/M with 1 <= k <= M, not {text!r}")
    return which, count


def shards_of(sizes: Mapping[str, int], count: int) -> list[set[str]]:
    """The files of each of ``count`` shards, from how many tests each file has: largest first (by name among equals),
    each to the shard with the fewest tests so far (the first among equals)."""
    shards: list[set[str]] = [set() for _ in range(count)]
    load = [0] * count
    for name in sorted(sizes, key=lambda each: (-sizes[each], each)):
        lightest = load.index(min(load))
        shards[lightest].add(name)
        load[lightest] += sizes[name]
    return shards


def _file(item: pytest.Item) -> str:
    """The item's file relative to tests/e2e, with ``/`` (as ``blocks.py`` names it)."""
    return item.path.resolve().relative_to(HERE).as_posix()


def _keep(config: pytest.Config, items: list[pytest.Item], kept: list[pytest.Item]) -> None:
    config.hook.pytest_deselected(items=[item for item in items if item not in kept])
    items[:] = kept


@pytest.hookimpl(trylast=True)
def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    block = os.environ.get(BLOCK)
    if block:
        if block not in BY_NAME:
            raise pytest.UsageError(f"{BLOCK}={block!r} is no block of tests/e2e/blocks.py: {', '.join(BY_NAME)}")
        homeless = sorted({_file(item) for item in items if block_of(_file(item)) is None})
        if homeless:
            raise pytest.UsageError(f"no block of tests/e2e/blocks.py runs {', '.join(homeless)}: add each to one")
        _keep(config, items, [item for item in items if _file(item) in BY_NAME[block].files])
    wanted = os.environ.get(SHARD)
    if wanted:
        which, count = shard_spec(wanted)
        sizes = Counter(item.nodeid.split("::", 1)[0] for item in items)
        kept_files = shards_of(sizes, count)[which - 1]
        _keep(config, items, [item for item in items if item.nodeid.split("::", 1)[0] in kept_files])


# ---------------------------------------------------------------------------------------------------------- the clock


def minutes(seconds: float) -> str:
    """``313.4`` as ``"5:13"``."""
    whole = int(seconds)
    return f"{whole // 60}:{whole % 60:02d}"


class Clock:
    """Says, as each test ends, when and how long it took; adds up the files; writes the timings file if asked to."""

    def __init__(self, config: pytest.Config) -> None:
        self.config = config
        self.started = time.monotonic()
        self.github = bool(os.environ.get("GITHUB_ACTIONS"))
        self.timings = Path(os.environ[TIMINGS]) if os.environ.get(TIMINGS) else None
        if self.timings:
            self.timings.parent.mkdir(parents=True, exist_ok=True)
            self.timings.write_text("", encoding="utf-8")
        self.file: str | None = None
        self.file_started = 0.0
        self.file_outcomes: Counter[str] = Counter()
        self.per_file: dict[str, float] = {}
        self.per_test: list[tuple[float, str, str]] = []
        self.test_seconds = 0.0
        self.test_outcome = "passed"

    def say(self, line: str) -> None:
        reporter = self.config.pluginmanager.get_plugin("terminalreporter")
        if reporter is not None:
            reporter.write_line(line)

    def since(self) -> str:
        return f"{datetime.now():%H:%M:%S} +{minutes(time.monotonic() - self.started):>5}"

    def _close_file(self) -> None:
        if self.file is None:
            return
        took = time.monotonic() - self.file_started
        self.per_file[self.file] = took
        if self.github:
            self.say("::endgroup::")
        counts = ", ".join(f"{count} {outcome}" for outcome, count in sorted(self.file_outcomes.items()))
        self.say(f"■ {self.since()}  {minutes(took)}  {self.file}: {counts}")
        self.file = None

    @pytest.hookimpl(tryfirst=True)
    def pytest_runtest_logstart(self, nodeid: str, location) -> None:  # noqa: ARG002
        file = nodeid.split("::", 1)[0]
        if file != self.file:
            self._close_file()
            self.file, self.file_started, self.file_outcomes = file, time.monotonic(), Counter()
            self.say(("::group::" if self.github else "▶ ") + f"{self.since()}  {file}")
        self.test_seconds, self.test_outcome = 0.0, "passed"

    def pytest_runtest_logreport(self, report: pytest.TestReport) -> None:
        self.test_seconds += report.duration
        if hasattr(report, "wasxfail"):
            self.test_outcome = "xfailed" if report.skipped else "xpassed"
        elif report.failed:
            self.test_outcome = "failed" if report.when == "call" else "error"
        elif report.skipped and self.test_outcome == "passed":
            self.test_outcome = "skipped"
        if report.when != "teardown":
            return
        self.file_outcomes[self.test_outcome] += 1
        name = report.nodeid.split("::", 1)[-1]
        if self.test_outcome != "skipped":  # a skip costs nothing and would bury the lines that tell
            self.say(f"  {self.since()}  {self.test_seconds:6.1f} s  {self.test_outcome:<7}  {name}")
            self.per_test.append((self.test_seconds, self.test_outcome, report.nodeid))
        if self.timings:
            entry = {
                "test": report.nodeid,
                "seconds": round(self.test_seconds, 2),
                "outcome": self.test_outcome,
                "ended": datetime.now().isoformat(timespec="seconds"),
                "browser": os.environ.get("CLAUDIA_E2E_BROWSER", "chromium"),
                "block": os.environ.get(BLOCK, ""),
            }
            with self.timings.open("a", encoding="utf-8") as out:
                out.write(json.dumps(entry) + "\n")

    @pytest.hookimpl(wrapper=True)
    def pytest_report_teststatus(self, report: pytest.TestReport, config: pytest.Config):  # noqa: ARG002
        """No progress dots: the clock's lines say more, and dots between them would only break them up."""
        status = yield
        if isinstance(status, tuple) and len(status) == 3 and isinstance(status[1], str):
            return (status[0], "", status[2])
        return status

    @pytest.hookimpl(wrapper=True)
    def pytest_runtestloop(self, session: pytest.Session):  # noqa: ARG002
        """The last file's total, as soon as its last test is done (before pytest reports the failures)."""
        try:
            return (yield)
        finally:
            self._close_file()

    def pytest_terminal_summary(self, terminalreporter) -> None:
        if not self.per_file:
            return
        total = time.monotonic() - self.started
        lines = [f"Time per file (the run took {minutes(total)}):"]
        lines += [f"  {minutes(took):>6}  {file}" for file, took in sorted(self.per_file.items(), key=lambda e: -e[1])]
        lines.append("The slowest tests:")
        lines += [
            f"  {seconds:6.1f} s  {outcome:<7}  {nodeid}"
            for seconds, outcome, nodeid in sorted(self.per_test)[-15:][::-1]
        ]
        terminalreporter.section("clock")
        for line in lines:
            terminalreporter.write_line(line)
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            title = os.environ.get(BLOCK) or "tests/e2e"
            rows = "\n".join(
                f"| {file} | {minutes(took)} |" for file, took in sorted(self.per_file.items(), key=lambda e: -e[1])
            )
            with open(summary, "a", encoding="utf-8") as out:
                out.write(f"### {title}: {minutes(total)}\n\n| file | minutes |\n|---|---|\n{rows}\n\n")


def pytest_configure(config: pytest.Config) -> None:
    if os.environ.get(CLOCK):
        config.pluginmanager.register(Clock(config), "claudia-e2e-clock")

"""What every end-to-end test shares: running a part of them (PROC-83).

CI runs the specs in shards side by side, so that no job reaches its time limit: ``CLAUDIA_E2E_SHARD=2/3`` keeps the
second of three shards (``./run-e2e.sh regression --only pytest --shard 2/3``). A file stays whole, in one shard; the
files are dealt out largest first, each to the shard that has the fewest tests so far, so the shards hold about as many
tests each and together hold every test exactly once.
"""

from __future__ import annotations

import os
from collections import Counter
from collections.abc import Mapping

import pytest

SHARD = "CLAUDIA_E2E_SHARD"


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


@pytest.hookimpl(tryfirst=True)
def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    wanted = os.environ.get(SHARD)
    if not wanted:
        return
    which, count = shard_spec(wanted)
    sizes = Counter(item.nodeid.split("::", 1)[0] for item in items)
    kept_files = shards_of(sizes, count)[which - 1]
    kept = [item for item in items if item.nodeid.split("::", 1)[0] in kept_files]
    config.hook.pytest_deselected(items=[item for item in items if item not in kept])
    items[:] = kept

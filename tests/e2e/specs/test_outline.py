"""The outline panel of composes: the steps of ``claudiaoffice-log/specs/composes/outline.feature`` (E9.12, D1920 to
D1924).

Bound before its steps are written (task S4 of E9.12): every scenario is skipped with the words of its first step
that has no code, so the run lists what the spec promises and the tests do not check yet.
"""

from __future__ import annotations

from pytest_bdd import scenarios

scenarios("../../../claudiaoffice-log/specs/composes/outline.feature")

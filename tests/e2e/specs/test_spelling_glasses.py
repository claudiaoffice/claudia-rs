"""``claudiaoffice-log/specs/composes/spelling-glasses.feature`` (E17.3): misspelled words marked in their language,
alternatives offered and taken. The steps are in ``glasses_steps.py``; the scenarios tagged ``@unit:`` are checked by
the tests they name."""

from __future__ import annotations

from glasses_steps import *  # noqa: F403 - the steps and the server are fixtures, which pytest finds in this module
from pytest_bdd import scenarios

scenarios("../../../claudiaoffice-log/specs/composes/spelling-glasses.feature")

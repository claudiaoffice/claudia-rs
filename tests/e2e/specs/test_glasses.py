"""``claudiaoffice-log/specs/composes/glasses.feature`` (E17.6): putting glasses on and off, only she sees the
glosses, reaching them by pointer and keyboard, dismissing them. The steps are in ``glasses_steps.py``; the scenarios
tagged ``@unit:`` are checked by the tests they name."""

from __future__ import annotations

from glasses_steps import *  # noqa: F403 - the steps and the server are fixtures, which pytest finds in this module
from pytest_bdd import scenarios

scenarios("../../../claudiaoffice-log/specs/composes/glasses.feature")

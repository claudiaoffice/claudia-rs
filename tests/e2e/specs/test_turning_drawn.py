"""A turned object looks the same on screen, in the print preview and in the PDF, in every app: the steps of
``claudiaoffice-log/specs/objects/turning-drawn.feature`` (E10.31; UX-51, CODE-115 to CODE-118; D1700 to D1708).

A step that has no code yet skips its scenario with its words (``conftest.py``).
"""

from __future__ import annotations

from pytest_bdd import scenarios

scenarios("../../../claudiaoffice-log/specs/objects/turning-drawn.feature")

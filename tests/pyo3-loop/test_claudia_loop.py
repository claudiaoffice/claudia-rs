"""The PyO3 loop's plugin, run on a small source of its own: a package ``fakecore`` whose module ``names`` a shim
``fakeshim`` replaces, as ``claudia_py.names`` replaces ``claudia_core.names`` (D3016)."""

from __future__ import annotations

import os
from pathlib import Path

import pytest

HERE = Path(__file__).parent


@pytest.fixture
def source(pytester: pytest.Pytester, monkeypatch: pytest.MonkeyPatch) -> pytest.Pytester:
    """A source with an ini file at its root, a package whose module the tests use through the package, a conftest
    that imports the package, and a shim with the module's public API."""
    pytester.makeini("[pytest]\n")
    package = pytester.mkpydir("fakecore")
    (package / "__init__.py").write_text("from .names import LIMIT, Taken, kind\n")
    (package / "names.py").write_text(
        "LIMIT = 60\n_PRIVATE = 1\n\ndef kind():\n    return 'python'\n\nclass Taken:\n    pass\n"
    )
    pytester.makepyfile(fakeshim="LIMIT = 60\n\ndef kind():\n    return 'rust'\n\nclass Taken:\n    pass\n")
    pytester.makeconftest("import fakecore\n\nimport pytest\n\n@pytest.fixture\ndef answer():\n    return 42\n")
    pytester.makepyfile(test_kind="import fakecore\n\ndef test_kind():\n    assert fakecore.kind() == 'python'\n")
    shims(pytester, "fakeshim")
    monkeypatch.setenv("PYTHONPATH", os.pathsep.join([str(HERE), str(pytester.path)]))
    return pytester


def shims(pytester: pytest.Pytester, shim: str) -> None:
    (pytester.path / "shims.toml").write_text(f'[shims]\n"fakecore.names" = "{shim}"\n')


def run(pytester: pytest.Pytester, *args: str) -> pytest.RunResult:
    return pytester.runpytest_subprocess(
        "-p", "claudia_loop", f"--claudia-shims={pytester.path / 'shims.toml'}",
        f"--claudia-changed={pytester.path / 'changed'}",
        f"--ignore={pytester.path / 'changed'}", *args,
    )  # fmt: skip


def test_the_package_uses_the_shim_also_where_the_sources_conftest_imports_it_first(source):
    result = run(source)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*assert 'rust' == 'python'*"])


def test_the_report_says_which_module_was_swapped_for_which_shim(source):
    run(source).stdout.fnmatch_lines(["PyO3 loop: fakecore.names -> fakeshim"])


def test_a_shim_that_lacks_a_public_name_of_its_module_stops_the_run(source):
    source.makepyfile(thinshim="def kind():\n    return 'rust'\n")
    shims(source, "thinshim")
    result = run(source)
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*the shim thinshim lacks LIMIT, Taken of fakecore.names*"])


def test_a_shim_class_that_lacks_a_public_method_of_its_class_stops_the_run(source):
    (source.path / "fakecore" / "names.py").write_text(
        "LIMIT = 60\n\ndef kind():\n    return 'python'\n\nclass Taken:\n    def take(self):\n        pass\n"
        "    def _hidden(self):\n        pass\n"
    )
    result = run(source)
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*the shim fakeshim lacks Taken.take of fakecore.names*"])


def test_a_module_deep_in_its_package_is_swapped_before_the_package_is_imported(source):
    deep = source.mkpydir("fakecore/sub")
    (deep / "deep.py").write_text("def kind():\n    return 'python'\n")
    (source.path / "fakecore" / "__init__.py").write_text(
        "from .names import LIMIT, Taken, kind\nfrom .sub.deep import kind as deep_kind\n"
    )
    source.makepyfile(deepshim="def kind():\n    return 'rust'\n")
    (source.path / "shims.toml").write_text(
        '[shims]\n"fakecore.names" = "fakeshim"\n"fakecore.sub.deep" = "deepshim"\n'
    )
    source.makepyfile(test_kind="import fakecore\n\ndef test_kind():\n    assert fakecore.deep_kind() == 'rust'\n")
    run(source).assert_outcomes(passed=1)


def test_a_package_imported_before_the_swap_stops_the_run(source):
    result = run(source, "-p", "fakecore")
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*fakecore was imported before the PyO3 loop could put a shim in place*"])


def test_a_changed_copy_runs_in_place_of_the_original_with_the_sources_fixtures(source):
    copy = source.path / "changed" / "test_kind.py"
    copy.parent.mkdir()
    copy.write_text(
        "# Changed by D3016: the shim answers 'rust'\nimport fakecore\n\n"
        "def test_kind(answer):\n    assert (fakecore.kind(), answer) == ('rust', 42)\n"
    )
    run(source, "-v").stdout.fnmatch_lines(["test_kind.py::test_kind PASSED*"])


def test_a_changed_copy_imports_the_siblings_of_its_original(source):
    tests = source.mkdir("deeper")
    (tests / "helper.py").write_text("ANSWER = 'rust'\n")
    (tests / "test_alone.py").write_text("def test_alone():\n    assert False\n")
    copy = source.path / "changed" / "deeper" / "test_alone.py"
    copy.parent.mkdir(parents=True)
    copy.write_text(
        "# Changed by D3016: imports a sibling\nfrom helper import ANSWER\n\n"
        "def test_alone():\n    assert ANSWER == 'rust'\n"
    )
    run(source, "deeper").assert_outcomes(passed=1)


def test_a_changed_copy_that_cites_no_decision_stops_the_run(source):
    copy = source.path / "changed" / "test_kind.py"
    copy.parent.mkdir()
    copy.write_text("import fakecore\n\ndef test_kind():\n    assert fakecore.kind() == 'rust'\n")
    result = run(source)
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*does not begin with '# Changed by D<number>: <why>'*"])


def test_a_changed_copy_of_a_file_the_source_does_not_have_stops_the_run(source):
    copy = source.path / "changed" / "test_gone.py"
    copy.parent.mkdir()
    copy.write_text("# Changed by D3016: a file the source does not have\n")
    result = run(source)
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*test_gone.py changes no test file of the source*"])


def test_the_table_of_shims_names_only_shims_that_claudia_py_has():
    import tomllib

    table = tomllib.loads((HERE / "shims.toml").read_text(encoding="utf-8"))["shims"]
    assert table == {"claudia_core.names": "claudia_py.names"}

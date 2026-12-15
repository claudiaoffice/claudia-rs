"""The PyO3 loop's pytest plugin (D3016): runs the Python core's tests against Rust without changing the source.

Loaded with ``-p claudia_loop`` (this folder on ``PYTHONPATH``), it does two things:

- **Swaps** each module named in ``shims.toml`` for its shim from ``claudia_py`` before anything imports the Python
  core, so that the package's own ``from .names import ...`` binds the Rust functions. A shim that lacks a public name
  of its module stops the run: a test that cannot reach the Rust code would pass for nothing.
- **Runs changed copies.** A test file that a rethink changed is kept under ``changed/`` at its path in the source,
  and runs in place of the original, at the original's place, so that the source's fixtures still apply. Its first
  line cites the decision that changed it: ``# Changed by D3xxx: <why>``.
"""

from __future__ import annotations

import ast
import importlib
import importlib.util
import re
import sys
import tomllib
from pathlib import Path
from types import ModuleType

import pytest

HERE = Path(__file__).parent
CITATION = re.compile(r"# Changed by D\d+: \S")


def pytest_addoption(parser: pytest.Parser) -> None:
    group = parser.getgroup("claudia_loop", "the PyO3 loop")
    group.addoption("--claudia-shims", default=str(HERE / "shims.toml"), help="the table of shims")
    group.addoption("--claudia-changed", default=str(HERE / "changed"), help="the folder of changed test files")


@pytest.hookimpl(tryfirst=True)
def pytest_load_initial_conftests(early_config: pytest.Config) -> None:
    """Before the source's conftest files, which import the Python core. Options are not parsed yet, only known."""
    table = Path(early_config.known_args_namespace.claudia_shims)
    shims = tomllib.loads(table.read_text(encoding="utf-8"))["shims"]
    early_config.stash[SWAPPED] = [swap(module, shim) for module, shim in shims.items()]


def swap(module: str, shim_path: str) -> str:
    """Puts the shim in the module's place and says so, for the report's header."""
    package = module.partition(".")[0]
    if package in sys.modules:
        raise pytest.UsageError(f"{package} was imported before the PyO3 loop could put a shim in place of {module}")
    shim = shim_module(shim_path)
    missing = sorted(public_names(module) - set(dir(shim)))
    if missing:
        raise pytest.UsageError(f"the shim {shim_path} lacks {', '.join(missing)} of {module}")
    sys.modules[module] = shim
    return f"{module} -> {shim_path}"


def shim_module(path: str) -> ModuleType:
    """``claudia_py.names``: the extension's submodule, reached by attribute, since it is not importable by name."""
    top, *rest = path.split(".")
    shim = importlib.import_module(top)
    for name in rest:
        shim = getattr(shim, name)
    return shim


def public_names(module: str) -> set[str]:
    """The names a module defines at its top that do not begin with ``_``, read from its source without importing it."""
    package, _, leaf = module.rpartition(".")
    spec = importlib.util.find_spec(package)
    if spec is None or not spec.submodule_search_locations:
        raise pytest.UsageError(f"cannot find the package {package} of {module}")
    source = Path(spec.submodule_search_locations[0], f"{leaf}.py").read_text(encoding="utf-8")
    names: set[str] = set()
    for node in ast.parse(source).body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            names.add(node.name)
        elif isinstance(node, ast.Assign):
            names.update(target.id for target in node.targets if isinstance(target, ast.Name))
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            names.add(node.target.id)
    return {name for name in names if not name.startswith("_")}


def pytest_pycollect_makemodule(module_path: Path, parent: pytest.Collector) -> pytest.Module | None:
    copy = changed_copy(parent.config, module_path)
    if copy is None:
        return None
    module = ChangedModule.from_parent(parent, path=module_path)
    module.copy = copy
    return module


def pytest_configure(config: pytest.Config) -> None:
    """Every changed copy cites its decision and has an original in the source, or the run stops."""
    folder = Path(config.getoption("claudia_changed"))
    for copy in sorted(folder.rglob("*.py")) if folder.is_dir() else []:
        if not CITATION.match(copy.read_text(encoding="utf-8").partition("\n")[0]):
            raise pytest.UsageError(f"{copy} does not begin with '# Changed by D<number>: <why>'")
        if not (config.rootpath / copy.relative_to(folder)).is_file():
            raise pytest.UsageError(f"{copy} changes no test file of the source at {config.rootpath}")


def changed_copy(config: pytest.Config, original: Path) -> Path | None:
    """The changed copy of a test file of the source; ``None`` when there is none."""
    try:
        relative = original.relative_to(config.rootpath)
    except ValueError:
        return None
    copy = Path(config.getoption("claudia_changed")) / relative
    return copy if copy.is_file() else None


class ChangedModule(pytest.Module):
    """A test file of the source whose code comes from its changed copy."""

    copy: Path

    def _getobj(self) -> ModuleType:
        name = f"claudia_loop_changed.{'.'.join(self.path.relative_to(self.config.rootpath).with_suffix('').parts)}"
        spec = importlib.util.spec_from_file_location(name, self.copy)
        if spec is None or spec.loader is None:
            raise self.CollectError(f"cannot load {self.copy}")
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        spec.loader.exec_module(module)
        return module


SWAPPED = pytest.StashKey[list[str]]()


def pytest_report_header(config: pytest.Config) -> list[str]:
    return [f"PyO3 loop: {line}" for line in config.stash.get(SWAPPED, [])]

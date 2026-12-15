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
    missing = sorted(public_names(module) - shim_names(shim))
    if missing:
        raise pytest.UsageError(f"the shim {shim_path} lacks {', '.join(missing)} of {module}")
    if package in sys.modules:
        raise pytest.UsageError(f"{package} was imported while the PyO3 loop checked the shim of {module}")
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
    """The names a module defines at its top that do not begin with ``_``, and ``Class.method`` for the public methods
    of its public classes, read from its source without importing it or its package."""
    names: set[str] = set()
    for node in ast.parse(module_source(module).read_text(encoding="utf-8")).body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            names.add(node.name)
        elif isinstance(node, ast.ClassDef):
            names.add(node.name)
            names.update(f"{node.name}.{method}" for method in methods(node))
        elif isinstance(node, ast.Assign):
            names.update(target.id for target in node.targets if isinstance(target, ast.Name))
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            names.add(node.target.id)
    return {name for name in names if not any(part.startswith("_") for part in name.split("."))}


def methods(cls: ast.ClassDef) -> set[str]:
    return {node.name for node in cls.body if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))}


def module_source(module: str) -> Path:
    """The source file of ``module``. Only the top-level package is looked up: ``find_spec`` of a nested package
    imports its parents, whose imports would bind the module's Python code before the swap."""
    top, *middle, leaf = module.split(".")
    spec = importlib.util.find_spec(top)
    if spec is None or not spec.submodule_search_locations:
        raise pytest.UsageError(f"cannot find the package {top} of {module}")
    folder = Path(spec.submodule_search_locations[0], *middle)
    for candidate in (folder / f"{leaf}.py", folder / leaf / "__init__.py"):
        if candidate.is_file():
            return candidate
    raise pytest.UsageError(f"cannot find the source of {module} in {folder}")


def shim_names(shim: ModuleType) -> set[str]:
    """What the shim offers, in the form of :func:`public_names`."""
    names = set(dir(shim))
    for name in list(names):
        value = getattr(shim, name)
        if isinstance(value, type):
            names.update(f"{name}.{member}" for member in dir(value))
    return names


def pytest_configure(config: pytest.Config) -> None:
    """Every changed copy cites its decision and has an original in the source, or the run stops."""
    folder = Path(config.getoption("claudia_changed"))
    for copy in sorted(folder.rglob("*.py")) if folder.is_dir() else []:
        if not CITATION.match(copy.read_text(encoding="utf-8").partition("\n")[0]):
            raise pytest.UsageError(f"{copy} does not begin with '# Changed by D<number>: <why>'")
        if not (config.rootpath / copy.relative_to(folder)).is_file():
            raise pytest.UsageError(f"{copy} changes no test file of the source at {config.rootpath}")


def pytest_pycollect_makemodule(module_path: Path, parent: pytest.Collector) -> pytest.Module | None:
    copy = changed_copy(parent.config, module_path)
    if copy is None:
        return None
    module = ChangedModule.from_parent(parent, path=module_path)
    module.copy = copy
    return module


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
        # As pytest's default import mode does for the original: its folder first on the path, for its siblings.
        folder = str(self.path.parent)
        if folder not in sys.path:
            sys.path.insert(0, folder)
        spec.loader.exec_module(module)
        return module


SWAPPED = pytest.StashKey[list[str]]()


def pytest_report_header(config: pytest.Config) -> list[str]:
    return [f"PyO3 loop: {line}" for line in config.stash.get(SWAPPED, [])]

#!/usr/bin/env python3
"""Write the public API of each published library crate to api/<package>.txt, or check that the files are current.

A change to a crate's public API then shows in review as a diff of its file, as it does in the api/current.txt of each
AndroidX library. cargo-public-api renders the API from rustdoc JSON. It and the nightly that writes the JSON are
pinned, as another version of either can render the same API differently.

With --uses, it checks instead that the components, the plugins and fixtures/blocks name nothing that the engine or the
host hides from its public API, so that each builds on what an outside crate can use. That needs no toolchain, so CI runs
it on every pull request, a change to the host alone included.
"""

from __future__ import annotations

import argparse
from collections.abc import Iterable, Iterator
import difflib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

NIGHTLY = "nightly-2026-12-03"
CARGO_PUBLIC_API = "0.53.0"
ROOT = Path(__file__).resolve().parents[2]
API = ROOT / "api"

# The layers above the engine, and the fixture that is built as an outside crate is.
FIRST_PARTY = ("crates/gpui-android-components/src", "crates/gpui-android-material-symbols/src", "plugins", "fixtures/blocks")
ENGINE = ("crates/gpui-android-core/src", "crates/gpui-android-wire/src", "crates/gpui-android-layout/src")
HOST = "android/host/src/main"

FN_RE = re.compile(r'^pub (?:const )?(?:async )?(?:unsafe )?(?:extern "[^"]+" )?fn (.+)$')
# A module is named only as a path's segment, `module::`, and the other items as words.
RUST_ITEM_RE = re.compile(
    r"\b(?:(?P<module>mod)|struct|enum|union|trait|fn|type|const|static(?: mut)?|macro_rules!) (?P<name>(?!fn\b)\w+)"
)
RUST_HIDDEN_RE = re.compile(r"#\[doc\(hidden\)\]")
# The start of an attribute or annotation, and of the brackets that it may open.
ATTRIBUTE_RE = re.compile(r"#!?\[|@(?:\w+:)?[\w.]+\(?")
KOTLIN_ITEM_RE = re.compile(
    r"\b(?:class|interface|object|fun|val|var) (?:<[^>]*> )?(?:\w+(?:<[^>]*>)?\??\.)?(?P<name>(?!interface\b)\w+)"
)
# With a use-site target, such as `@get:`, or the package.
KOTLIN_HIDDEN_RE = re.compile(r"@(?:\w+:)?(?:[\w.]+\.)?RestrictTo\(")
# A string or character literal, which is kept, or a comment.
LITERAL_OR_COMMENT_RE = re.compile(r'"""[\s\S]*?"""|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'|/\*[\s\S]*?\*/|//[^\n]*')


def published_libraries(metadata: dict) -> list[tuple[str, str]]:
    """Name each publishable package that has a library, with the library's name."""
    libraries = []
    for package in metadata["packages"]:
        if package["publish"] == []:
            continue
        for target in package["targets"]:
            if {"lib", "rlib", "proc-macro"} & set(target["kind"]):
                libraries.append((package["name"], target["name"].replace("-", "_")))
    return sorted(libraries)


def self_type(impl: str) -> str | None:
    """The type that an `impl Trait for Type` line implements the trait for, or None for an inherent impl."""
    depth = 0
    start = None
    for index, char in enumerate(impl):
        if char in "<([":
            depth += 1
        elif char in ">)]":
            depth -= 1
        elif depth == 0 and impl.startswith(" for ", index):
            start = index + len(" for ")
        elif depth == 0 and impl.startswith(" where ", index):
            return impl[start:index] if start else None
    return impl[start:] if start else None


def without_impl_methods(lines: Iterable[str]) -> Iterator[str]:
    """Drop the methods of each trait impl, which the trait lists.

    cargo-public-api lists every method of a trait again under each type that implements it, and each impl again under
    the trait and its re-exports: the helper methods of `Styled` alone come to more than 100,000 lines.
    """
    implementor = None
    for line in lines:
        if line.startswith("impl"):
            implementor = self_type(line)
        elif implementor and (method := FN_RE.match(line)) and method[1].startswith(f"{implementor}::"):
            continue
        elif not line.startswith((f"pub type {implementor}::", f"pub const {implementor}::")):
            implementor = None
        yield line


def without_comments(source: str) -> str:
    """`source` without its comments, on the lines that it had."""
    return LITERAL_OR_COMMENT_RE.sub(
        lambda found: found[0] if found[0][0] in "\"'" else "\n" * found[0].count("\n"), source
    )


def hidden_items(
    files: Iterable[Path], marker: re.Pattern, item_re: re.Pattern, root: Path
) -> tuple[dict[re.Pattern, tuple[str, Path]], list[str]]:
    """Match a use of each item that follows `marker`, past the attributes and annotations before it, and name each
    marker that hides what `item_re` cannot name, such as a field."""
    hidden = {}
    unknown = []
    for path in files:
        source = without_comments(path.read_text(encoding="utf-8"))
        for found in marker.finditer(source):
            index, depth = found.end(), sum(map(found[0].count, "([")) - sum(map(found[0].count, ")]"))
            while True:
                while depth and index < len(source):
                    depth += {"(": 1, "[": 1, ")": -1, "]": -1}.get(source[index], 0)
                    index += 1
                while index < len(source) and source[index].isspace():
                    index += 1
                if not (attribute := ATTRIBUTE_RE.match(source, index)):
                    break
                index, depth = attribute.end(), sum(map(attribute[0].count, "(["))
            following = source[index:].partition("\n")[0].strip()
            if item := item_re.search(following):
                use = rf"\b{item['name']}::" if item.groupdict().get("module") else rf"\b{item['name']}\b"
                hidden[re.compile(use)] = (item["name"], path)
            else:
                line = source.count("\n", 0, found.start()) + 1
                unknown.append(
                    f"{path.relative_to(root).as_posix()}:{line}: `{found[0]}` hides `{following}`, which this check "
                    "cannot name: name it in public_api.py"
                )
    return hidden, unknown


def privileged_uses(root: Path) -> list[str]:
    """Each place where a first-party crate or plugin names an item hidden from the API of the layer below it."""
    rust, unknown = hidden_items(
        (path for directory in ENGINE for path in (root / directory).rglob("*.rs")), RUST_HIDDEN_RE, RUST_ITEM_RE, root
    )
    kotlin, unknown_kotlin = hidden_items((root / HOST).rglob("*.kt"), KOTLIN_HIDDEN_RE, KOTLIN_ITEM_RE, root)
    uses = unknown + unknown_kotlin
    for directory in FIRST_PARTY:
        for path in sorted((root / directory).rglob("*")):
            hidden = {".rs": rust, ".kt": kotlin}.get(path.suffix)
            if not hidden:
                continue
            source = without_comments(path.read_text(encoding="utf-8"))
            for number, line in enumerate(source.splitlines(), start=1):
                for use, (name, owner) in hidden.items():
                    if use.search(line):
                        uses.append(
                            f"{path.relative_to(root).as_posix()}:{number}: names `{name}`, which "
                            f"{owner.relative_to(root).as_posix()} hides from its public API"
                        )
    return uses


def run(command: list[str], **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(command, check=True, cwd=ROOT, **kwargs)


def install_tools() -> None:
    run(["rustup", "toolchain", "install", NIGHTLY, "--profile", "minimal", "--no-self-update"])
    installed = subprocess.run(["cargo", "public-api", "--version"], capture_output=True, text=True, check=False)
    if installed.returncode != 0 or installed.stdout.split()[-1:] != [CARGO_PUBLIC_API]:
        run(["cargo", "install", "--locked", "cargo-public-api", "--version", CARGO_PUBLIC_API])


def render(rustdoc_json: Path) -> str:
    api = run(
        [
            "cargo",
            "public-api",
            "--rustdoc-json",
            str(rustdoc_json),
            "--omit",
            "blanket-impls,auto-trait-impls",
            "--color",
            "never",
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
    ).stdout
    # Sorted, so that a new path to an item, such as a re-export, adds a line rather than moving the item's.
    return "".join(f"{line}\n" for line in sorted(set(without_impl_methods(api.splitlines()))))


def public_apis() -> dict[Path, str]:
    metadata = json.loads(
        run(["cargo", "metadata", "--no-deps", "--format-version", "1"], capture_output=True, text=True).stdout
    )
    libraries = published_libraries(metadata)
    install_tools()
    packages = [arg for package, _ in libraries for arg in ("--package", package)]
    env = {**os.environ, "RUSTDOCFLAGS": "-Z unstable-options --output-format json"}
    run(["cargo", f"+{NIGHTLY}", "doc", "--no-deps", "--all-features", *packages], env=env)
    doc = Path(metadata["target_directory"]) / "doc"
    return {API / f"{package}.txt": render(doc / f"{library}.json") for package, library in libraries}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if a file in api/ is not current, and write none")
    parser.add_argument("--uses", action="store_true", help="only check what first-party code names")
    args = parser.parse_args(argv)

    if args.uses:
        failures = privileged_uses(ROOT)
        for failure in failures:
            print(f"error: {failure}", file=sys.stderr)
        return 1 if failures else 0

    failures = []
    apis = public_apis()
    for path in sorted(set(API.glob("*.txt")) - set(apis)):
        if args.check:
            failures.append(f"{path.relative_to(ROOT).as_posix()} is of no published library: delete it")
        else:
            path.unlink()
    for path, api in apis.items():
        current = path.read_text(encoding="utf-8") if path.exists() else ""
        if current == api:
            continue
        name = path.relative_to(ROOT).as_posix()
        if args.check:
            diff = list(difflib.unified_diff(current.splitlines(), api.splitlines(), name, "rendered", lineterm=""))
            print("\n".join(diff[:200] + ["..."] * (len(diff) > 200)))
            failures.append(f"{name} is not the crate's public API: run python3 .github/scripts/public_api.py")
        else:
            API.mkdir(exist_ok=True)
            path.write_text(api, encoding="utf-8", newline="\n")
            print(f"wrote {name}")

    for failure in failures:
        print(f"error: {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())

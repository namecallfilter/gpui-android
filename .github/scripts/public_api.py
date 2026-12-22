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

from upstream_gpui_watch import synced_version

NIGHTLY = "nightly-2026-12-03"
CARGO_PUBLIC_API = "0.53.0"
ROOT = Path(__file__).resolve().parents[2]
API = ROOT / "api"

# The layers above the engine, and the fixture that is built as an outside crate is.
FIRST_PARTY = ("crates/gpui-android-components/src", "crates/gpui-android-material-symbols/src", "plugins", "fixtures/blocks")
ENGINE = ("crates/gpui-android-core/src", "crates/gpui-android-wire/src", "crates/gpui-android-layout/src")
HOST = "android/host/src/main"

GPUI = API / "gpui"
GPUI_DIFFERENCES = GPUI / "differences.txt"
# GPUI's API differs by platform, and Linux's is the one that CI and each contributor can render.
GPUI_TARGET = "x86_64-unknown-linux-gnu"
CORE = API / "gpui-android-core.txt"

FN_RE = re.compile(r'^pub (?:const )?(?:async )?(?:unsafe )?(?:extern "[^"]+" )?fn (.+)$')
ITEM_RE = re.compile(
    r"^(?:#\[[^\]]*\] )*pub (?:(?P<kind>(?:(?:const|async|unsafe|extern \"\w+\") )*fn|struct|enum|union"
    r"|(?:unsafe |auto )?trait|type|const|static|mod|macro|proc macro) )?(?P<rest>\w+::.+)$"
)
# A re-export that cargo-public-api cannot follow into the crate it names: a macro's, a glob's or a crate's.
REEXPORT_RE = re.compile(r"^pub (?:use|extern crate) (?P<path>\S+)$")
REEXPORT = "pub use"
REASON_RE = re.compile(r"^(?:desktop: .+|different: .+|replaced by (?P<replacement>.+?)(?:: .+)?|not ported: #\d+)$")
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


def item_path(rest: str) -> str:
    """The path that `rest` starts with, without its generic arguments or a macro's `!`."""
    path = []
    depth = 0
    for index, char in enumerate(rest):
        if char == "<":
            depth += 1
        elif char == ">":
            depth -= 1
        elif depth == 0:
            if char in " (=,{" or (char == ":" and ":" not in (rest[index - 1], rest[index + 1 : index + 2])):
                break
            path.append(char)
    return "".join(path).removesuffix("!")


def without_generic_parameters(line: str) -> str:
    """`line` without the generic parameters of the function it declares, and without its where clause."""
    line = line.partition(" where ")[0]
    if not (function := re.search(r"\bfn (?:[^(]*::)?\w+<", line)):
        return line
    depth = 0
    for index in range(function.end() - 1, len(line)):
        depth += {"<": 1, ">": -1}.get(line[index], 0)
        if depth == 0:
            return line[: function.end() - 1] + line[index + 1 :]
    return line


def signature(line: str, path: str) -> str:
    """`line` in a form that GPUI's rendering and ours share when the item is the same for an app.

    Paths are cut to their last segment and lifetimes to `'_`, and a variant drops its discriminant. A function keeps its parameters and result, without its
    generic parameters, their bounds, or `'static` in a parameter's.
    """
    owner = path.split("::")[-2] if path.count("::") > 1 else ""
    line = re.sub(r"#\[repr\([^)]*\)\] ", "", line)
    line = re.sub(r"\b(?:\w+::)+", "", line)
    line = re.sub(r"^(pub \w+) = -?\d+$", r"\1", line)
    line = re.sub(r"^(pub struct \w+(?:<[^()]*>)?)\(.*\)", r"\1", line)
    line = without_generic_parameters(re.sub(r"\bconst (?=(?:\w+ )*fn )", "", line))
    line = re.sub(r" \+ 'static\b|(?<!&)'static \+ ", "", line)
    line = re.sub(r"'(?!static\b)\w+", "'_", line)
    line = re.sub(r"(?<=&)'_ |<'_>|'_, |, '_| \+ '_", "", line)
    return re.sub(rf"\b{owner}<[^<>]*>", owner, re.sub(r"\bSelf\b", owner, line)) if owner else line


def items(listing: str) -> dict[str, frozenset[str]]:
    """Each item of an API listing by path, with its signatures."""
    parsed = []
    for line in listing.splitlines():
        if reexport := REEXPORT_RE.match(line):
            parsed.append(("use", reexport["path"], REEXPORT))
        elif item := ITEM_RE.match(line):
            parsed.append((item["kind"] or "", item_path(item["rest"]), line))
    parents = set(re.findall(r"^pub mod (\S+)$", listing, re.MULTILINE))
    parents.update(path for kind, path, _ in parsed if kind.endswith("trait"))
    found: dict[str, set[str]] = {}
    for kind, path, line in parsed:
        # An anonymous re-export, `use Trait as _`, names nothing, and a trait impl's associated type is the impl's.
        if "_" in path.split("::") or (kind == "type" and path.rpartition("::")[0] not in parents):
            continue
        found.setdefault(path, set()).add(line if kind == "use" else signature(line, path))
    return {path: frozenset(signatures) for path, signatures in found.items()}


def differences(theirs: str, ours: str) -> dict[str, str]:
    """GPUI's items that `ours` lacks or has with another signature, by path, as what is wrong with each.

    A re-export that only names an item needs only an item at its path. An item inside one that `ours` lacks or
    re-exports is left out, as is a re-export of one that is reported.
    """
    their_items = items(theirs)
    our_items = items(ours)
    modules = set(re.findall(r"^pub mod (\S+)$", theirs, re.MULTILINE))
    reexported = {path for path, signatures in our_items.items() if signatures == {REEXPORT}}

    def same(path: str, signatures: frozenset[str]) -> bool:
        ours = our_items.get(path)
        return ours is not None and (ours == signatures or {REEXPORT} in (ours, signatures))

    wrong = {
        path: "is missing" if path not in our_items else f"is `{' / '.join(sorted(signatures))}` in GPUI"
        for path, signatures in their_items.items()
        if not same(path, signatures) and not any(path.startswith(f"{reexport}::") for reexport in reexported)
    }

    def reported(path: str) -> bool:
        segments = path.split("::")
        inside = any(wrong.get("::".join(segments[:end])) == "is missing" for end in range(1, len(segments)))
        reexport = any(
            "::".join(segments[:end]) in modules and "::".join(segments[: end - 1] + segments[end:]) in wrong
            for end in range(2, len(segments))
        )
        return not inside and not reexport

    return {path: what for path, what in sorted(wrong.items()) if reported(path)}


def unlisted_differences(theirs: str, ours: str, listed: str) -> list[str]:
    """What is wrong with `listed`, the list of GPUI's items that `ours` lacks or has differently, by reason.

    Each reason is a line of its own, and the paths that it is the reason for are indented below it.
    """
    found = differences(theirs, ours)
    their_paths = set(items(theirs))
    our_paths = set(items(ours))
    entries = set()
    failures = []
    reasoned = False
    for number, line in enumerate(listed.splitlines(), start=1):
        if line[:1].isspace():
            if not reasoned:
                failures.append(f"line {number}: `{line.strip()}` has no reason above it")
            entries.add(line.strip())
            continue
        reasoned = reasoned or bool(line)
        if line and not (reason := REASON_RE.match(line)):
            failures.append(
                f"line {number}: `{line}` is not `desktop: …`, `different: …`, `replaced by …` or `not ported: #…`"
            )
        elif line and (replacement := reason["replacement"] or "").startswith("gpui::") and replacement not in our_paths:
            failures.append(f"line {number}: `{replacement}` is not in gpui-android-core's API")
    for path in sorted(entries - set(found)):
        gone = "is not in GPUI's API" if path not in their_paths else "is no longer missing or different"
        failures.append(f"`{path}` {gone}: remove it from the list")
    for path, wrong in found.items():
        if path not in entries:
            failures.append(f"GPUI's `{path}` {wrong}: port it, or list it with a reason")
    return failures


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


def target_directory() -> Path:
    metadata = run(["cargo", "metadata", "--no-deps", "--format-version", "1"], capture_output=True, text=True)
    return Path(json.loads(metadata.stdout)["target_directory"])


def rustdoc_json(*args: str) -> None:
    env = {**os.environ, "RUSTDOCFLAGS": "-Z unstable-options --output-format json"}
    run(["cargo", f"+{NIGHTLY}", "doc", "--no-deps", *args], env=env)


def public_apis() -> tuple[dict[Path, str], str]:
    """The public API of each published library, by the file in api/ that holds it, and the core's API with the items
    that it re-exports from the others, which is the API to compare with GPUI's."""
    metadata = json.loads(
        run(["cargo", "metadata", "--no-deps", "--format-version", "1"], capture_output=True, text=True).stdout
    )
    libraries = published_libraries(metadata)
    install_tools()
    rustdoc_json("--all-features", *(arg for package, _ in libraries for arg in ("--package", package)))
    doc = Path(metadata["target_directory"]) / "doc"
    rendered = {library: render(doc / f"{library}.json") for _, library in libraries}
    core = dict(libraries)[CORE.stem]
    reexports = external_reexports(json.loads((doc / f"{core}.json").read_text(encoding="utf-8")))
    return (
        {API / f"{package}.txt": rendered[library] for package, library in libraries},
        with_reexported_items(rendered[core], reexports, rendered),
    )


def external_reexports(rustdoc: dict) -> dict[str, list[str]]:
    """Each re-export of another crate's item other than a macro, by the path that it gives the item, with the paths in
    that crate that its item may have in the crate's own API: the path where it is defined, or its name at the root."""
    index = rustdoc["index"]
    found = {}

    def visit(module: int, path: str) -> None:
        for item in map(index.get, map(str, index[str(module)]["inner"]["module"]["items"])):
            if not item or item["visibility"] != "public":
                continue
            if "module" in item["inner"]:
                visit(item["id"], f"{path}::{item['name']}")
            if "use" not in item["inner"] or (target := item["inner"]["use"]["id"]) is None:
                continue
            use = item["inner"]["use"]
            if str(target) in index:
                if use["is_glob"] and "module" in index[str(target)]["inner"]:
                    visit(target, path)
            elif not use["is_glob"] and (summary := rustdoc["paths"].get(str(target))):
                if summary["kind"] not in ("macro", "proc_attribute", "proc_derive", "module"):
                    defined = summary["path"]
                    found[f"{path}::{use['name']}"] = ["::".join(defined), f"{defined[0]}::{defined[-1]}"]

    visit(rustdoc["root"], index[str(rustdoc["root"])]["name"])
    return found


def with_reexported_items(listing: str, reexports: dict[str, list[str]], sources: dict[str, str]) -> str:
    """`listing` with the items of each crate that it re-exports from, by `sources`, in place of their re-exports.

    cargo-public-api names an item that another crate defines only as `pub use`, so its methods, fields and variants
    would be left out.
    """
    lines = set(listing.splitlines())
    for path, candidates in reexports.items():
        source = sources.get(candidates[0].split("::")[0], "")
        for defined in candidates:
            moved = {
                line.replace(defined, path, 1)
                for line in source.splitlines()
                if (item := ITEM_RE.match(line)) and re.fullmatch(rf"{re.escape(defined)}(?:::.+)?", item_path(item["rest"]))
            }
            if moved:
                lines.discard(f"pub use {path}")
                lines |= moved
                break
    return "".join(f"{line}\n" for line in sorted(lines))


def gpui_api(version: str) -> str:
    """GPUI's public API at `version`, as crates.io has it, with the items that it re-exports from its own crates."""
    install_tools()
    run(["rustup", "target", "add", "--toolchain", NIGHTLY, GPUI_TARGET])
    project = target_directory() / "gpui-api"
    (project / "src").mkdir(parents=True, exist_ok=True)
    (project / "src" / "lib.rs").write_text("", encoding="utf-8")
    (project / "Cargo.toml").write_text(
        f'[package]\nname = "gpui-api"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n'
        f'[dependencies]\ngpui = {{ version = "={version}", features = ["test-support"] }}\n\n[workspace]\n',
        encoding="utf-8",
    )
    manifest = ["--manifest-path", str(project / "Cargo.toml"), "--target-dir", str(project / "target")]
    rustdoc_json(*manifest, "--package", "gpui", "--target", GPUI_TARGET)
    doc = project / "target" / GPUI_TARGET / "doc"
    reexports = external_reexports(json.loads((doc / "gpui.json").read_text(encoding="utf-8")))

    metadata = run(["cargo", "metadata", "--format-version", "1", *manifest[:2]], capture_output=True, text=True, encoding="utf-8")
    metadata = json.loads(metadata.stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    gpui = next(node for node in metadata["resolve"]["nodes"] if packages[node["id"]]["name"] == "gpui")
    libraries = {
        target["name"].replace("-", "_"): f"{package['name']}@{package['version']}"
        for package in (packages[dependency["pkg"]] for dependency in gpui["deps"])
        for target in package["targets"]
        if "lib" in target["kind"]
    }
    crates = sorted({candidates[0].split("::")[0] for candidates in reexports.values()} & set(libraries))
    rustdoc_json(*manifest, *(arg for crate in crates for arg in ("--package", libraries[crate])), "--target", GPUI_TARGET)
    sources = {crate: render(doc / f"{crate}.json") for crate in crates}
    return with_reexported_items(render(doc / "gpui.json"), reexports, sources)


def gpui_failures(core_api: str) -> list[str]:
    """What is wrong with the list of GPUI's items that the core lacks or has differently, at the synced release."""
    listing = GPUI / f"{synced_version()}.txt"
    if not listing.exists():
        return [f"{listing.relative_to(ROOT).as_posix()} is missing: run python3 .github/scripts/public_api.py --gpui"]
    failures = [
        f"{path.relative_to(ROOT).as_posix()} is of no GPUI release that the core follows: delete it"
        for path in sorted(GPUI.glob("*.txt"))
        if path not in (listing, GPUI_DIFFERENCES)
    ]
    listed = GPUI_DIFFERENCES.read_text(encoding="utf-8") if GPUI_DIFFERENCES.exists() else ""
    name = GPUI_DIFFERENCES.relative_to(ROOT).as_posix()
    differences = unlisted_differences(listing.read_text(encoding="utf-8"), core_api, listed)
    return failures + [f"{name}: {failure}" for failure in differences]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if a file in api/ is not current, and write none")
    parser.add_argument("--uses", action="store_true", help="only check what first-party code names")
    parser.add_argument(
        "--gpui", action="store_true", help="write api/gpui/<version>.txt, the API of the GPUI release that the core follows"
    )
    args = parser.parse_args(argv)

    if args.uses:
        failures = privileged_uses(ROOT)
        for failure in failures:
            print(f"error: {failure}", file=sys.stderr)
        return 1 if failures else 0

    if args.gpui:
        version = synced_version()
        api = gpui_api(version)
        for path in GPUI.glob("*.txt"):
            if path != GPUI_DIFFERENCES:
                path.unlink()
        GPUI.mkdir(parents=True, exist_ok=True)
        (GPUI / f"{version}.txt").write_text(api, encoding="utf-8", newline="\n")
        print(f"wrote api/gpui/{version}.txt")
        return 0

    failures = []
    apis, core = public_apis()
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
    failures += gpui_failures(core)

    for failure in failures:
        print(f"error: {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Unit tests for the public API files' rendering and the check of first-party crates."""

from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import public_api  # noqa: E402


class WithoutImplMethodsTest(unittest.TestCase):
    def test_keeps_a_trait_impl_and_its_associated_items_but_not_its_methods(self) -> None:
        lines = [
            "pub struct gpui::Div",
            "impl gpui::Styled for gpui::Div",
            "pub fn gpui::Div::p_1(self) -> Self",
            "impl<T: gpui::Half> core::convert::From<gpui::Bounds<T>> for gpui::Bounds<T> where T: core::fmt::Debug",
            "pub fn gpui::Bounds<T>::from(gpui::Bounds<T>) -> Self",
            "impl gpui::IntoElement for gpui::Div",
            "pub type gpui::Div::Element = gpui::Div",
            "pub fn gpui::Div::into_element(self) -> Self::Element",
            "pub fn gpui::div() -> gpui::Div",
            "impl gpui::Div",
            "pub fn gpui::Div::id(self, impl core::convert::Into<gpui::ElementId>) -> gpui::Stateful<Self>",
        ]
        self.assertEqual(
            list(public_api.without_impl_methods(lines)),
            [
                "pub struct gpui::Div",
                "impl gpui::Styled for gpui::Div",
                "impl<T: gpui::Half> core::convert::From<gpui::Bounds<T>> for gpui::Bounds<T> where T: core::fmt::Debug",
                "impl gpui::IntoElement for gpui::Div",
                "pub type gpui::Div::Element = gpui::Div",
                "pub fn gpui::div() -> gpui::Div",
                "impl gpui::Div",
                "pub fn gpui::Div::id(self, impl core::convert::Into<gpui::ElementId>) -> gpui::Stateful<Self>",
            ],
        )


class PublishedLibrariesTest(unittest.TestCase):
    def test_names_the_library_of_each_publishable_package(self) -> None:
        def package(name: str, publish: list | None, *kinds: list[str]) -> dict:
            targets = [{"name": name.replace("-", "_") if "bin" not in kind else name, "kind": kind} for kind in kinds]
            return {"name": name, "publish": publish, "targets": targets}

        metadata = {
            "packages": [
                package("gpui-android-core", None, ["lib"], ["test"]),
                package("gpui-android-macros", None, ["proc-macro"]),
                package("gpui-android-wasm", None, ["cdylib", "rlib"]),
                package("gpui-android-cli", None, ["bin"]),
                package("fixture_hello", [], ["cdylib", "rlib"]),
            ]
        }
        self.assertEqual(
            public_api.published_libraries(metadata),
            [
                ("gpui-android-core", "gpui_android_core"),
                ("gpui-android-macros", "gpui_android_macros"),
                ("gpui-android-wasm", "gpui_android_wasm"),
            ],
        )


class PrivilegedUsesTest(unittest.TestCase):
    def test_finds_first_party_code_that_names_what_the_engine_or_host_hides(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = {
                "crates/gpui-android-core/src/lib.rs": (
                    "#[doc(hidden)]\npub mod private {}\n\n/// Not for apps.\n#[doc(hidden)]\n#[derive(\n    Debug,\n    Clone,\n)]\n"
                    "pub struct ViewElement;\n\npub struct Open {\n    #[doc(hidden)]\n    pub token: u32,\n}\n\n"
                    "#[doc(hidden)]\npub const fn macro_id() -> u32 {\n    0\n}\n"
                ),
                "android/host/src/main/kotlin/GpuiView.kt": (
                    "@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)\nfun inspectNodes(kind: Int): List<Int> = emptyList()\n\n"
                    "@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP) fun peek(): Int = 0\n\nval types = \"*/*\"\n\n"
                    "@RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)\nfun interface Probe\n\n/** Read by tests. */\n"
                    "@get:RestrictTo(RestrictTo.Scope.LIBRARY_GROUP)\nval depth: Int get() = 0\n"
                ),
                "crates/gpui-android-components/src/card.rs": (
                    "// A ViewElement is fine to mention.\nlet a = gpui::private::anyhow!(\"private\");\n"
                    "let b = gpui::ViewElement::new(card);\nlet id = gpui::macro_id();\n"
                ),
                "plugins/video/android/src/main/kotlin/VideoPlugin.kt": (
                    "/** Calls [inspectNodes] once. */\nval nodes = view.inspectNodes()\nval top = view.peek()\n"
                    "val probe = Probe { }\nval d = view.depth\n"
                ),
                "fixtures/blocks/src/lib.rs": 'let c = "private";\n',
            }
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text, encoding="utf-8")

            self.assertEqual(
                public_api.privileged_uses(root),
                [
                    "crates/gpui-android-core/src/lib.rs:13: `#[doc(hidden)]` hides `pub token: u32,`, which this check "
                    "cannot name: name it in public_api.py",
                    "crates/gpui-android-components/src/card.rs:2: names `private`, which "
                    "crates/gpui-android-core/src/lib.rs hides from its public API",
                    "crates/gpui-android-components/src/card.rs:3: names `ViewElement`, which "
                    "crates/gpui-android-core/src/lib.rs hides from its public API",
                    "crates/gpui-android-components/src/card.rs:4: names `macro_id`, which "
                    "crates/gpui-android-core/src/lib.rs hides from its public API",
                    "plugins/video/android/src/main/kotlin/VideoPlugin.kt:2: names `inspectNodes`, which "
                    "android/host/src/main/kotlin/GpuiView.kt hides from its public API",
                    "plugins/video/android/src/main/kotlin/VideoPlugin.kt:3: names `peek`, which "
                    "android/host/src/main/kotlin/GpuiView.kt hides from its public API",
                    "plugins/video/android/src/main/kotlin/VideoPlugin.kt:4: names `Probe`, which "
                    "android/host/src/main/kotlin/GpuiView.kt hides from its public API",
                    "plugins/video/android/src/main/kotlin/VideoPlugin.kt:5: names `depth`, which "
                    "android/host/src/main/kotlin/GpuiView.kt hides from its public API",
                ],
            )


if __name__ == "__main__":
    unittest.main()

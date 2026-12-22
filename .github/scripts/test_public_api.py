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


GPUI_API = """pub mod gpui
pub mod gpui::prelude
pub enum gpui::ArcCow<'a, T: ?core::marker::Sized>
pub gpui::ArcCow::Borrowed(&'a T)
pub trait gpui::AppContext
pub use gpui::AppContext
pub use gpui::bench
pub use gpui::register_action
pub enum gpui::ClickEvent
pub gpui::ClickEvent::Mouse(gpui::MouseClickEvent)
pub fn gpui::ClickEvent::modifiers(&self) -> gpui::Modifiers
pub fn gpui::Context<'a, T>::notify(&mut self)
pub fn gpui::Div::id(self, impl core::convert::Into<gpui::ElementId>) -> gpui::Stateful<Self>
pub trait gpui::FluentBuilder
pub fn gpui::FluentBuilder::when(self, bool, impl core::ops::function::FnOnce(Self) -> Self) -> Self
pub trait gpui::prelude::FluentBuilder
pub fn gpui::prelude::FluentBuilder::when(self, bool, impl core::ops::function::FnOnce(Self) -> Self) -> Self
pub enum gpui::FollowMode
pub gpui::FollowMode::Tail
pub enum gpui::LineCap
pub gpui::LineCap::Butt
pub trait gpui::Styled
pub fn gpui::Styled::bg<F>(self, F) -> Self where F: core::convert::Into<gpui::Fill>
pub fn gpui::Window::play_system_bell(&self)
"""

OUR_API = """pub mod gpui
pub mod gpui::prelude
pub use gpui::ArcCow
pub trait gpui::AppContext
pub macro gpui::register_action!
pub struct gpui::ClickEvent
pub fn gpui::ClickEvent::modifiers(&self) -> gpui::Modifiers
pub fn gpui::Context<T>::notify(&mut self)
pub fn gpui::Div::id(self, impl core::convert::Into<gpui_android_core::ElementId>) -> gpui::Stateful<gpui::Div>
#[repr(u8)] pub enum gpui::LineCap
pub gpui::LineCap::Butt = 0
pub trait gpui::Styled
pub fn gpui::Styled::bg<F>(self, F) -> Self where F: core::convert::Into<gpui::Fill>, Self: core::marker::Sized
pub fn gpui::Window::appearance(&self) -> gpui::WindowAppearance
"""

LISTED = """desktop: the system bell
\tgpui::Window::play_system_bell
different: tests are plain #[test] functions
\tgpui::bench
not ported: #907
\tgpui::AppContext
different: a click is one struct for a tap, a mouse click and a key
\tgpui::ClickEvent
\tgpui::ClickEvent::Mouse
replaced by gpui::Window::appearance: a sentence on why
\tgpui::FluentBuilder
not ported: #904
\tgpui::FollowMode
"""


class DifferencesFromGpuiTest(unittest.TestCase):
    def test_reports_what_is_missing_or_different_once_and_not_what_differs_only_in_how_it_is_written(self) -> None:
        self.assertEqual(
            public_api.differences(GPUI_API, OUR_API),
            {
                "gpui::AppContext": "is `pub trait AppContext / pub use` in GPUI",
                "gpui::ClickEvent": "is `pub enum ClickEvent` in GPUI",
                "gpui::ClickEvent::Mouse": "is missing",
                "gpui::FluentBuilder": "is missing",
                "gpui::FollowMode": "is missing",
                "gpui::Window::play_system_bell": "is missing",
                "gpui::bench": "is missing",
            },
        )

    def test_accepts_a_list_that_gives_each_difference_a_reason(self) -> None:
        self.assertEqual(public_api.unlisted_differences(GPUI_API, OUR_API, LISTED), [])

    def test_fails_for_a_difference_that_the_list_does_not_name(self) -> None:
        listed = LISTED.replace("\tgpui::FollowMode\n", "")
        self.assertEqual(
            public_api.unlisted_differences(GPUI_API, OUR_API, listed),
            ["GPUI's `gpui::FollowMode` is missing: port it, or list it with a reason"],
        )

    def test_fails_for_an_entry_or_reason_that_is_not_true(self) -> None:
        listed = (
            "\tgpui::Div::id\n"
            + LISTED.replace("gpui::Window::appearance", "gpui::Window::theme").replace("not ported: #904", "later")
            + "\tgpui::Nope\n"
        )
        self.assertEqual(
            public_api.unlisted_differences(GPUI_API, OUR_API, listed),
            [
                "line 1: `gpui::Div::id` has no reason above it",
                "line 11: `gpui::Window::theme` is not in gpui-android-core's API",
                "line 13: `later` is not `desktop: …`, `different: …`, `replaced by …` or `not ported: #…`",
                "`gpui::Div::id` is no longer missing or different: remove it from the list",
                "`gpui::Nope` is not in GPUI's API: remove it from the list",
            ],
        )


class ReexportedItemsTest(unittest.TestCase):
    def test_lists_the_items_that_gpui_re_exports_from_its_crates_under_gpuis_paths(self) -> None:
        def use(source: str, target: int, glob: bool = False) -> dict:
            name = source.rpartition("::")[2]
            return {"visibility": "public", "inner": {"use": {"source": source, "name": name, "id": target, "is_glob": glob}}}

        rustdoc = {
            "root": 0,
            "index": {
                "0": {"id": 0, "name": "gpui", "visibility": "public", "inner": {"module": {"items": [1, 2, 3, 4]}}},
                "1": {"id": 1, "name": "executor", "visibility": "default", "inner": {"module": {"items": [5]}}},
                "2": use("executor", 1, glob=True),
                "3": use("gpui_macros::test", 21),
                "4": use("gpui_util::arc_cow::ArcCow", 22),
                "5": use("gpui_scheduler::Task", 20),
            },
            "paths": {
                "20": {"crate_id": 1, "path": ["gpui_scheduler", "executor", "Task"], "kind": "struct"},
                "21": {"crate_id": 2, "path": ["gpui_macros", "test"], "kind": "proc_attribute"},
                "22": {"crate_id": 3, "path": ["gpui_util", "arc_cow", "ArcCow"], "kind": "enum"},
            },
        }
        reexports = public_api.external_reexports(rustdoc)
        self.assertEqual(
            reexports,
            {
                "gpui::Task": ["gpui_scheduler::executor::Task", "gpui_scheduler::Task"],
                "gpui::ArcCow": ["gpui_util::arc_cow::ArcCow", "gpui_util::ArcCow"],
            },
        )

        listing = "pub use gpui::Task\npub use gpui::ArcCow\npub use gpui::test\npub struct gpui::Div\n"
        scheduler = (
            "pub struct gpui_scheduler::Task<T>(_)\npub fn gpui_scheduler::Task<T>::is_ready(&self) -> bool\n"
            "pub struct gpui_scheduler::TaskLabel\n"
        )
        self.assertEqual(
            public_api.with_reexported_items(listing, reexports, {"gpui_scheduler": scheduler}).splitlines(),
            [
                "pub fn gpui::Task<T>::is_ready(&self) -> bool",
                "pub struct gpui::Div",
                "pub struct gpui::Task<T>(_)",
                "pub use gpui::ArcCow",
                "pub use gpui::test",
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

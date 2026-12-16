/// Makes a function the app's entry point on Android, as [`main`](macro@crate::native::main) does.
///
/// # Examples
///
/// ```
/// use gpui::Application;
///
/// fn app() {
/// 	Application::new().run(|_cx| {
/// 		// Open the app's window.
/// 	});
/// }
///
/// gpui::native::android_entry!(app);
/// ```
#[doc(hidden)]
#[deprecated(note = "use `#[gpui::native::main]` instead")]
#[macro_export]
macro_rules! __android_entry {
	($main:path) => {
		#[unsafe(no_mangle)]
		fn gpui_native_android_main() {
			$main();
		}
	};
}

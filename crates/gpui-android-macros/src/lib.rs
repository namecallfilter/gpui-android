//! The attribute macro of gpui-android, which apps take through the `gpui-android` crate as
//! `#[gpui::android::main]`.

use proc_macro::{Ident, Span, TokenStream, TokenTree};

/// Exports the function as `gpui_android_main`, the symbol that the Android host runs, and that the
/// `gpui_android_start` export of a guest built for `wasm32` runs. Built for another target, such as
/// a desktop that runs the app's tests, the crate exports nothing, so one binary can link the
/// crates of several apps.
///
/// The function itself is left as it is. It can be any function of a module, with any name and
/// visibility, but it takes no parameters, returns nothing, and is neither `async`, `unsafe` nor
/// generic.
#[proc_macro_attribute]
pub fn main(attr: TokenStream, item: TokenStream) -> TokenStream {
	let added = match entry_point(attr, item.clone()) {
		Ok(name) => bridge(&name),
		Err(error) => error,
	};
	let mut output = item;
	output.extend(added);
	output
}

/// Returns the name of the annotated function, or the `compile_error!` that says why it cannot be
/// an entry point.
fn entry_point(attr: TokenStream, item: TokenStream) -> Result<Ident, TokenStream> {
	if let Some(argument) = attr.into_iter().next() {
		return Err(compile_error(
			argument.span(),
			"`#[gpui::android::main]` takes no arguments",
		));
	}

	let mut tokens = item.into_iter();
	let mut unsafety = None;
	// rustc has parsed the item, so what comes before `fn` is in order, and the tokens there that are
	// not words belong to attributes, a visibility or an ABI.
	loop {
		match tokens.next() {
			Some(TokenTree::Ident(word)) => match word.to_string().as_str() {
				"fn" => break,
				"pub" | "const" | "extern" => {}
				// `unsafe extern` also begins a block of foreign items, so the word alone does not
				// make the item a function.
				"unsafe" => unsafety = Some(word.span()),
				"async" => {
					return Err(compile_error(
						word.span(),
						"the app's entry point cannot be `async`",
					));
				}
				_ => return Err(not_a_function(word.span())),
			},
			Some(_) => {}
			None => return Err(not_a_function(Span::call_site())),
		}
	}
	if let Some(span) = unsafety {
		return Err(compile_error(
			span,
			"the app's entry point cannot be `unsafe`",
		));
	}
	let Some(TokenTree::Ident(name)) = tokens.next() else {
		return Err(not_a_function(Span::call_site()));
	};
	match tokens.next() {
		Some(TokenTree::Group(parameters)) if parameters.stream().is_empty() => Ok(name),
		Some(TokenTree::Group(parameters)) => Err(compile_error(
			parameters.span(),
			"the app's entry point cannot have parameters",
		)),
		_ => Err(compile_error(
			name.span(),
			"the app's entry point cannot be generic",
		)),
	}
}

/// Returns the function that runs the entry point, which Android and `wasm32` export.
///
/// Every target makes it, so that each checks the entry point alike, and a desktop, which exports
/// nothing, still uses the entry point. It calls the entry point through `self`, so that one named
/// `gpui_android_main` is not the function itself, and returns what the entry point returns, which
/// is therefore `()` or `!`.
fn bridge(entry_point: &Ident) -> TokenStream {
	format!(
		"const _: () = {{
			#[cfg_attr(any(target_os = \"android\", target_arch = \"wasm32\"), unsafe(no_mangle))]
			fn gpui_android_main() {{
				self::{entry_point}()
			}}
			let _ = gpui_android_main;
		}};"
	)
	.parse()
	.expect("a constant that names a function that calls a function is valid Rust")
}

fn not_a_function(span: Span) -> TokenStream {
	compile_error(span, "only a function can be the app's entry point")
}

fn compile_error(span: Span, message: &str) -> TokenStream {
	let error: TokenStream = format!("::core::compile_error! {{ {message:?} }}")
		.parse()
		.expect("a macro call with a string literal is valid Rust");
	error
		.into_iter()
		.map(|mut token| {
			token.set_span(span);
			token
		})
		.collect()
}

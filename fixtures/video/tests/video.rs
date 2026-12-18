use std::collections::HashMap;

use fixture_video::{LARGE, SMALL};
use gpui::android::{HostEvent, HostRequest, NodeId, TestApp};
use gpui_android_layout::{Frame, LayoutTree, Size};
use gpui_android_video::NATIVE_VIEW;
use gpui_android_wire::{Batch, Op, Prop, PropChange};

struct Host {
	tree: LayoutTree,
	views: HashMap<String, NodeId>,
}

impl Host {
	fn frame(&mut self, app: &mut TestApp, name: &str) -> [f32; 4] {
		for bytes in app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			self.tree
				.apply(&batch)
				.expect("the engine sends a well-formed tree");
			for op in batch.ops() {
				let Op::SetProps { node, props } = op else {
					continue;
				};
				for change in props {
					if let PropChange::Set(Prop::NativeViewName(name)) = change {
						self.views.insert(name.to_owned(), node);
					}
				}
			}
		}
		let screen = Size {
			width: Some(400.),
			height: Some(800.),
		};
		self.tree.compute(screen, |_, _| Size {
			width: 120.,
			height: 20.,
		});
		let node = self.views[name];
		let (
			_,
			Frame {
				x,
				y,
				width,
				height,
			},
		) = self
			.tree
			.frames()
			.find(|&(laid_out, _)| laid_out == node)
			.expect("each native view is laid out");
		[x, y, width, height]
	}
}

// The root is node 0, the block around the video node 1, the video node 2 and the row of buttons
// node 3, and the label of each button is the node after it.
const RESIZE: NodeId = NodeId(4);
const POSTER: NodeId = NodeId(6);
const FRAME: NodeId = NodeId(8);

fn opened() -> (TestApp, Host) {
	let mut app = TestApp::new();
	app.update(fixture_video::open)
		.expect("the app has no window yet");
	let host = Host {
		tree: LayoutTree::new(1.),
		views: HashMap::new(),
	};
	(app, host)
}

#[test]
fn the_video_is_as_wide_as_the_app_says_at_its_ratio_and_the_caption_as_large_as_it_measures() {
	let (mut app, mut host) = opened();

	assert_eq!(host.frame(&mut app, NATIVE_VIEW), [0., 0., LARGE, 135.]);
	assert_eq!(
		host.frame(&mut app, "caption"),
		[16., 227., 152., 36.],
		"the caption is 16 dp under the buttons, which are their 20 dp labels and 12 dp around \
		 them, and is what it measures, 16 dp to each side of it and 8 dp above and below it"
	);

	app.click(RESIZE);
	assert_eq!(
		host.frame(&mut app, NATIVE_VIEW),
		[0., 0., SMALL, 113.],
		"112.5 dp is rounded to the pixel"
	);
}

#[test]
fn a_poster_is_as_wide_as_the_video_and_a_frame_takes_its_room_from_the_video() {
	let (mut app, mut host) = opened();

	app.click(POSTER);
	assert_eq!(
		host.frame(&mut app, "poster"),
		[0., 0., LARGE, 20.],
		"the poster is as high as it measures"
	);

	app.click(FRAME);
	assert_eq!(
		host.frame(&mut app, "poster"),
		[0., 0., LARGE, 36.],
		"the frame is inside the width that the app gives the poster, and around what it measures"
	);

	app.click(POSTER);
	assert_eq!(
		host.frame(&mut app, NATIVE_VIEW),
		[0., 0., LARGE, 135.],
		"the frame is inside the size that the app gives the video"
	);
}

#[test]
fn picture_in_picture_shows_the_video_alone_in_the_view_it_has_and_gives_it_back() {
	let (mut app, mut host) = opened();
	host.frame(&mut app, NATIVE_VIEW);
	let player = host.views[NATIVE_VIEW];
	let changes = app
		.take_host_requests()
		.into_iter()
		.find_map(|request| match request {
			HostRequest::OpenStream {
				request,
				name: "gpui.picture_in_picture_changes",
				..
			} => Some(request),
			_ => None,
		})
		.expect("the app follows picture-in-picture");
	let mut tell = |shown: bool| {
		app.send(HostEvent::StreamItem {
			request: changes,
			value: shown.to_string(),
		});
		let frame = host.frame(&mut app, NATIVE_VIEW);
		assert_eq!(host.views[NATIVE_VIEW], player, "the video keeps its view");
		(frame, host.tree.frames().count())
	};

	let (frame, nodes) = tell(true);
	assert_eq!(frame, [0., 0., 400., 225.]);
	assert_eq!(
		nodes, 3,
		"the root, the block around the video and the video"
	);

	let (frame, _) = tell(false);
	assert_eq!(frame, [0., 0., LARGE, 135.]);
}

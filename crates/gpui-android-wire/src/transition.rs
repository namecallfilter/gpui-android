use crate::prop::PropId;
use crate::records::{Records, RecordsBuf, records};
use crate::timing::Timing;
use crate::value::wire_struct;

wire_struct! {
	/// How a node's prop moves to each new value that it is given, instead of taking it at once.
	Transition {
		prop: PropId,
		timing: Timing,
	}
}

/// The transitions of a node's props, at most one for each prop.
pub type Transitions<'text> = Records<'text, Transition>;

/// The transitions of a node's props as an engine keeps them, which is as it sends them.
pub type TransitionsBuf = RecordsBuf<Transition>;

records!(Transition);

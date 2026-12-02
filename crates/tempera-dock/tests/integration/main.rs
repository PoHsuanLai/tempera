//! All integration tests for `tempera-dock`, linked as one binary.
//!
//! One test binary per crate keeps `cargo test` to a single Bevy link here
//! instead of one per file. Add new test files as modules below.

mod drag_persist;
mod end_to_end;
mod section_containment;
mod strip_axis;
mod tree_geometry;

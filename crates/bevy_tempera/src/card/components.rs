//! Card markers (styled layer). The behaviour markers — [`Card`], [`CardHeader`]
//! and [`CardBody`] — are `bevy_tempera_widgets::card`'s.

use bevy::prelude::*;
use bevy::reflect::Reflect;

/// Marker on the header's title `Text`, so it can be repainted.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct CardTitle;

/// The chevron image, a child of the [`CardHeader`](bevy_tempera_widgets::card::CardHeader).
///
/// It finds its card state through the hierarchy: the header it is a child of
/// is a Bevy `Checkbox`, and `Checked` on it means expanded.
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default)]
pub struct CardChevron;

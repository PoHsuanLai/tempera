use bevy::prelude::*;

/// Marker on a tabs strip, next to Bevy's `TabList`. Lets the styled systems
/// tell a tempera strip from a bare `TabList` the host spawned itself.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct Tabs;

/// Marker on the indicator Node that slides under the selected tab.
#[derive(Component, Default, Debug, Reflect)]
#[reflect(Component)]
pub struct TabIndicator;

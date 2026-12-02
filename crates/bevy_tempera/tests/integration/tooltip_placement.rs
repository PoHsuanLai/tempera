//! Where a tooltip lands, with a real layout pass.
//!
//! Placement is Bevy's `Popover`; the popup is a child of its anchor. This
//! checks the three things that could go wrong with that: the popup is
//! positioned beside the anchor, it flips when the window edge is in the way,
//! and an `Overflow::clip` ancestor of the anchor does not cut it off.
//!
//! The text is not measured here (no text layout pass), so the popup is its
//! padding: small, but non-zero, which is all the geometry needs.

use bevy::camera::NormalizedRenderTarget;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerOver};
use bevy::picking::pointer::{Location, PointerId};
use bevy::prelude::*;
use bevy::ui::update::update_clipping_system;
use bevy::ui::{CalculatedClip, ComputedNode, OverrideClip, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::popover::PopoverPlugin;
use bevy_tempera::tooltip::{Tooltip, TooltipPopup, TooltipPosition, TooltipStylePlugin};

use super::layout_containment::layout_app;

fn tooltip_app() -> App {
    let mut app = layout_app();
    app.add_plugins(bevy::time::TimePlugin)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .add_plugins(bevy::text::TextPlugin)
        .add_plugins(bevy_tempera::theme::TemperaThemePlugin)
        .add_plugins(bevy_tempera::kbd::KbdStylePlugin)
        .add_plugins(PopoverPlugin)
        .add_plugins(TooltipStylePlugin);
    app.configure_sets(PostUpdate, UiSystems::PostLayout.after(UiSystems::Layout));
    app.add_systems(
        PostUpdate,
        update_clipping_system.in_set(UiSystems::PostLayout),
    );
    app.update();
    app
}

fn anchor_at(
    app: &mut App,
    parent: Option<Entity>,
    left: f32,
    top: f32,
    tooltip: Tooltip,
) -> Entity {
    let mut anchor = app.world_mut().spawn((
        Node {
            position_type: if parent.is_some() {
                PositionType::Relative
            } else {
                PositionType::Absolute
            },
            left: Val::Px(left),
            top: Val::Px(top),
            width: Val::Px(100.0),
            height: Val::Px(30.0),
            ..default()
        },
        tooltip,
    ));
    if let Some(parent) = parent {
        anchor.insert(ChildOf(parent));
    }
    anchor.id()
}

fn hover(app: &mut App, anchor: Entity) {
    app.world_mut().trigger(PointerOver {
        entity: anchor,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1000,
                    height: 1000,
                },
                position: Vec2::ZERO,
            },
        ),
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    for _ in 0..3 {
        app.update();
    }
}

fn popup(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<TooltipPopup>>()
        .single(app.world())
        .expect("exactly one popup")
}

/// (min, max) of a laid-out node in logical pixels.
fn rect(app: &App, e: Entity) -> (Vec2, Vec2) {
    let c = app
        .world()
        .get::<UiGlobalTransform>(e)
        .expect("laid out")
        .translation;
    let half = app.world().get::<ComputedNode>(e).expect("laid out").size() * 0.5;
    (c - half, c + half)
}

fn resolved(app: &App, popup: Entity) -> Option<TooltipPosition> {
    app.world()
        .get::<bevy_tempera::tooltip::TooltipSide>(popup)
        .map(|s| s.0)
}

#[test]
fn the_popup_sits_above_a_roomy_anchor_via_popover() {
    let mut app = tooltip_app();
    let anchor = anchor_at(&mut app, None, 450.0, 500.0, Tooltip::new("Save"));
    hover(&mut app, anchor);

    let popup = popup(&mut app);
    assert!(
        app.world()
            .get::<bevy::ui_widgets::popover::Popover>(popup)
            .is_some()
    );
    let (a_min, a_max) = rect(&app, anchor);
    let (p_min, p_max) = rect(&app, popup);
    assert!(
        p_max.y <= a_min.y,
        "popup {p_max:?} is not above anchor {a_min:?}"
    );
    assert!(p_max.y > 0.0 && p_min.y >= 0.0, "popup is on screen");
    let centre = |min: Vec2, max: Vec2| (min.x + max.x) * 0.5;
    assert!(
        (centre(p_min, p_max) - centre(a_min, a_max)).abs() < 1.0,
        "centred on the anchor"
    );
    assert_eq!(resolved(&app, popup), Some(TooltipPosition::Top));
}

#[test]
fn it_flips_to_the_bottom_at_the_top_edge() {
    let mut app = tooltip_app();
    let anchor = anchor_at(&mut app, None, 450.0, 0.0, Tooltip::new("Save"));
    hover(&mut app, anchor);

    let popup = popup(&mut app);
    let (_, a_max) = rect(&app, anchor);
    let (p_min, _) = rect(&app, popup);
    assert!(
        p_min.y >= a_max.y,
        "popup {p_min:?} should be below anchor {a_max:?}"
    );
    assert_eq!(resolved(&app, popup), Some(TooltipPosition::Bottom));
}

#[test]
fn an_explicit_right_flips_to_the_left_at_the_right_edge() {
    let mut app = tooltip_app();
    let anchor = anchor_at(
        &mut app,
        None,
        900.0,
        500.0,
        Tooltip::new("Save").position(TooltipPosition::Right),
    );
    hover(&mut app, anchor);

    let popup = popup(&mut app);
    // Right needs 100 + gap + popup width; the anchor ends at x=1000.
    assert_eq!(resolved(&app, popup), Some(TooltipPosition::Left));
    let (_, p_max) = rect(&app, popup);
    let (a_min, _) = rect(&app, anchor);
    assert!(p_max.x <= a_min.x);
}

#[test]
fn a_clipping_ancestor_does_not_clip_the_popup() {
    let mut app = tooltip_app();
    let clipper = app
        .world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(400.0),
            top: Val::Px(400.0),
            width: Val::Px(100.0),
            height: Val::Px(30.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .id();
    let anchor = anchor_at(&mut app, Some(clipper), 0.0, 0.0, Tooltip::new("Save"));
    hover(&mut app, anchor);

    let popup = popup(&mut app);
    // The popup is outside the clipper's 100x30 box...
    let (c_min, _) = rect(&app, clipper);
    let (_, p_max) = rect(&app, popup);
    assert!(p_max.y <= c_min.y, "popup should hang above the clipper");
    // ...and nothing clips it.
    assert!(app.world().get::<OverrideClip>(popup).is_some());
    assert!(
        app.world().get::<CalculatedClip>(popup).is_none(),
        "the clipping ancestor cut the tooltip off"
    );
}

#[test]
fn without_the_override_the_ancestor_would_clip_it() {
    // The control for the test above: this is the failure `OverrideClip`
    // exists to prevent, so the test above is not passing for the wrong reason.
    let mut app = tooltip_app();
    let clipper = app
        .world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(400.0),
            top: Val::Px(400.0),
            width: Val::Px(100.0),
            height: Val::Px(30.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .id();
    let anchor = anchor_at(&mut app, Some(clipper), 0.0, 0.0, Tooltip::new("Save"));
    hover(&mut app, anchor);
    let popup = popup(&mut app);

    app.world_mut().entity_mut(popup).remove::<OverrideClip>();
    app.update();
    assert!(
        app.world().get::<CalculatedClip>(popup).is_some(),
        "Bevy no longer clips absolute children of an Overflow::clip ancestor"
    );
}

/// The popup is an absolute child of the anchor with no width of its own, so
/// taffy gives its label the anchor's width to wrap into. On a 20px icon
/// button that is one word per line. The label must not wrap.
///
/// This harness runs no text measurement (see the module docs), so the popup's
/// size cannot show the wrap; the label's line-break mode is what decides it.
#[test]
fn a_long_label_is_not_wrapped_at_a_narrow_anchors_width() {
    use bevy::text::{LineBreak, TextLayout};

    let mut app = tooltip_app();
    let anchor = app
        .world_mut()
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(450.0),
                top: Val::Px(500.0),
                width: Val::Px(20.0),
                height: Val::Px(20.0),
                ..default()
            },
            Tooltip::new("A fairly long tooltip label"),
        ))
        .id();
    hover(&mut app, anchor);

    let popup = popup(&mut app);
    let label = app
        .world()
        .get::<Children>(popup)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<Text>(*c).is_some())
        .expect("the popup has a text label");
    let layout = app.world().get::<TextLayout>(label).expect("TextLayout");
    assert_eq!(
        layout.linebreak,
        LineBreak::NoWrap,
        "the label wraps at the anchor's width"
    );
}

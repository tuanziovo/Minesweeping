//! Board gestures consume real touch phases; synthesized pointer events never become a second tap.
use egui::{Event, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2};

const DRAG_SLOP: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct ViewTransform {
    pub scale: f32,
    pub offset: Vec2,
}

impl ViewTransform {
    /// Keep the board point under `from` under `to`, also when the scale hits its limits.
    pub fn anchor(&mut self, center: Pos2, from: Pos2, to: Pos2, factor: f32) {
        let old_scale = self.scale;
        self.scale = (old_scale * factor).clamp(0.5, 5.0);
        self.offset = to - center - (from - center - self.offset) * (self.scale / old_scale);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureAction {
    Tap { start: Pos2, end: Pos2 },
    LongPress { pos: Pos2 },
}

#[derive(Default, Debug)]
pub struct GestureFrame {
    pub action: Option<GestureAction>,
    pub press_pos: Option<Pos2>,
    /// Seconds until the next long-press deadline, not an animation frame interval.
    pub next_wake: Option<f64>,
    pub changed: bool,
    pub touch_frame: bool,
}

#[derive(Clone, Debug)]
struct Contact {
    device: TouchDeviceId,
    id: TouchId,
    pos: Pos2,
}

#[derive(Clone, Copy, Debug)]
struct Press {
    start: Pos2,
    last: Pos2,
    at: f64,
    dragging: bool,
    consumed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GestureState {
    contacts: Vec<Contact>,
    press: Option<Press>,
    captured: bool,
    /// Sticky until every finger is lifted; 2 -> 1 must never become a tap.
    multi: bool,
    mouse_down: bool,
    viewport: Option<Rect>,
}

impl GestureState {
    pub fn cancel(&mut self) {
        // Geometry belongs to the view, not to the cancelled contact stream.
        let viewport = self.viewport;
        *self = Self { viewport, ..Self::default() };
    }

    pub fn is_active(&self) -> bool {
        self.captured
    }

    pub fn press_origin(&self) -> Option<Pos2> {
        self.press.map(|p| p.start)
    }

    fn pair(&self) -> Option<(Pos2, f32)> {
        let a = self.contacts.first()?.pos;
        let b = self.contacts.get(1)?.pos;
        Some((a + (b - a) * 0.5, a.distance(b)))
    }

    fn begin(&mut self, pos: Pos2, now: f64, viewport: Rect) {
        self.captured = viewport.contains(pos);
        self.press = self.captured.then_some(Press {
            start: pos, last: pos, at: now, dragging: false, consumed: false,
        });
    }

    fn move_one(&mut self, pos: Pos2, transform: &mut ViewTransform) {
        if let Some(p) = &mut self.press {
            if !p.dragging && pos.distance(p.start) > DRAG_SLOP {
                p.dragging = true;
                p.last = p.start;
            }
            if p.dragging {
                transform.offset += pos - p.last;
            }
            p.last = pos;
        }
    }

    fn finish(&mut self, end: Pos2, viewport: Rect, frame: &mut GestureFrame) {
        if let Some(p) = self.press.take() {
            if !self.multi && !p.dragging && !p.consumed
                && end.distance(p.start) <= DRAG_SLOP && viewport.contains(end)
            {
                frame.action = Some(GestureAction::Tap { start: p.start, end });
            }
        }
        self.captured = false;
        self.multi = false;
        self.mouse_down = false;
    }

    pub fn update(
        &mut self,
        events: &[Event],
        now: f64,
        viewport: Rect,
        transform: &mut ViewTransform,
        long_press_delay: f64,
    ) -> GestureFrame {
        let touch_frame = !self.contacts.is_empty()
            || events.iter().any(|e| matches!(e, Event::Touch { .. }));
        if self.viewport.is_some_and(|previous| previous != viewport) {
            // Screen coordinates captured before rotation/inset changes no longer
            // identify the same board point. Releases must not use the new geometry.
            self.cancel();
        }
        self.viewport = Some(viewport);
        let mut frame = GestureFrame { touch_frame, ..Default::default() };
        let before = (transform.scale, transform.offset);
        for event in events {
            match event {
                Event::WindowFocused(false) => {
                    self.cancel();
                    frame.action = None;
                    // Ignore any stale release/start later in this focus-loss batch.
                    return frame;
                }
                Event::Touch { device_id, id, phase, pos, .. } => {
                    match phase {
                        TouchPhase::Start => {
                            if self.contacts.is_empty() {
                                self.mouse_down = false;
                                self.multi = false;
                                self.begin(*pos, now, viewport);
                            }
                            if !self.contacts.iter().any(|p| p.device == *device_id && p.id == *id) {
                                self.contacts.push(Contact { device: *device_id, id: *id, pos: *pos });
                            }
                            if self.contacts.len() > 1 {
                                self.multi = true;
                                self.press = None;
                                frame.action = None;
                            }
                        }
                        TouchPhase::Move => {
                            let old_pair = self.pair();
                            let Some(index) = self.contacts.iter().position(|p| p.device == *device_id && p.id == *id) else { continue };
                            let old_pos = self.contacts[index].pos;
                            self.contacts[index].pos = *pos;
                            if self.captured {
                                if let (Some((from, old_distance)), Some((to, distance))) = (old_pair, self.pair()) {
                                    let factor = if old_distance > 1.0 { distance / old_distance } else { 1.0 };
                                    transform.anchor(viewport.center(), from, to, factor);
                                } else if self.multi {
                                    transform.offset += *pos - old_pos;
                                } else {
                                    self.move_one(*pos, transform);
                                }
                            }
                        }
                        TouchPhase::End => {
                            if let Some(index) = self.contacts.iter().position(|p| p.device == *device_id && p.id == *id) {
                                self.contacts.remove(index);
                                if self.contacts.is_empty() {
                                    self.finish(*pos, viewport, &mut frame);
                                }
                            }
                        }
                        TouchPhase::Cancel => {
                            // Keep remaining contacts as a suppressed stream until all lift.
                            self.contacts.retain(|p| p.device != *device_id || p.id != *id);
                            self.press = None;
                            self.captured = false;
                            self.multi = !self.contacts.is_empty();
                            frame.action = None;
                        }
                    }
                }
                Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } if !touch_frame => {
                    if *pressed {
                        self.begin(*pos, now, viewport);
                        self.mouse_down = true;
                    } else if self.mouse_down {
                        self.finish(*pos, viewport, &mut frame);
                    }
                }
                Event::PointerMoved(pos) if !touch_frame && self.mouse_down => self.move_one(*pos, transform),
                Event::PointerGone if !touch_frame => self.cancel(),
                _ => {}
            }
        }
        if let Some(p) = &mut self.press {
            if !viewport.contains(p.last) {
                p.consumed = true;
            }
            if !p.dragging && !p.consumed {
                let remaining = (p.at + long_press_delay.max(0.0) - now).max(0.0);
                if remaining == 0.0 {
                    p.consumed = true;
                    frame.action = Some(GestureAction::LongPress { pos: p.start });
                } else {
                    frame.press_pos = Some(p.start);
                    if remaining.is_finite() && remaining <= 60.0 {
                        frame.next_wake = Some(remaining);
                    }
                }
            }
        }
        frame.changed = before != (transform.scale, transform.offset);
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Rect { Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0)) }
    fn transform() -> ViewTransform { ViewTransform { scale: 1.0, offset: Vec2::ZERO } }
    fn touch(id: u64, phase: TouchPhase, x: f32, y: f32) -> Event {
        Event::Touch { device_id: TouchDeviceId(0), id: TouchId(id), phase, pos: Pos2::new(x, y), force: None }
    }
    fn update(g: &mut GestureState, events: &[Event], now: f64, t: &mut ViewTransform) -> GestureFrame {
        g.update(events, now, area(), t, 0.4)
    }
    #[test]
    fn stationary_touch_fires_once_without_a_drag_event() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let f = update(&mut g, &[touch(1, TouchPhase::Start, 40.0, 40.0)], 0.0, &mut t);
        assert_eq!(f.next_wake, Some(0.4));
        assert!(matches!(update(&mut g, &[], 0.4, &mut t).action, Some(GestureAction::LongPress { .. })));
        assert_eq!(update(&mut g, &[], 0.8, &mut t).action, None);
        assert_eq!(update(&mut g, &[touch(1, TouchPhase::End, 40.0, 40.0)], 1.0, &mut t).action, None);
    }
    #[test]
    fn pinch_anchors_center_and_never_turns_remaining_finger_into_tap() {
        let (mut g, mut t) = (GestureState::default(), transform());
        update(&mut g, &[touch(1, TouchPhase::Start, 50.0, 100.0), touch(2, TouchPhase::Start, 150.0, 100.0)], 0.0, &mut t);
        update(&mut g, &[touch(2, TouchPhase::Move, 250.0, 100.0)], 0.1, &mut t);
        assert_eq!(t.scale, 2.0);
        assert_eq!(t.offset, Vec2::new(100.0, 50.0));
        update(&mut g, &[touch(2, TouchPhase::End, 250.0, 100.0)], 0.2, &mut t);
        update(&mut g, &[touch(1, TouchPhase::Move, 70.0, 130.0)], 0.25, &mut t);
        assert_eq!(t.offset, Vec2::new(120.0, 80.0));
        assert_eq!(update(&mut g, &[touch(1, TouchPhase::End, 70.0, 130.0)], 0.3, &mut t).action, None);
        assert_eq!(update(&mut g, &[], 2.0, &mut t).action, None);
    }
    #[test]
    fn cancellation_and_focus_loss_clear_pending_actions() {
        for cancel in [touch(1, TouchPhase::Cancel, 40.0, 40.0), Event::WindowFocused(false), Event::PointerGone] {
            let (mut g, mut t) = (GestureState::default(), transform());
            let start = if matches!(cancel, Event::PointerGone) {
                Event::PointerButton { pos: Pos2::new(40.0, 40.0), button: PointerButton::Primary, pressed: true, modifiers: Default::default() }
            } else { touch(1, TouchPhase::Start, 40.0, 40.0) };
            update(&mut g, &[start], 0.0, &mut t);
            update(&mut g, &[cancel], 0.1, &mut t);
            assert_eq!(update(&mut g, &[], 1.0, &mut t).action, None);
            assert!(!g.is_active());
        }
    }
    #[test]
    fn drag_outside_and_synthetic_pointer_do_not_click() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let pointer = |pressed| Event::PointerButton { pos: Pos2::new(40.0, 40.0), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        update(&mut g, &[pointer(true), touch(1, TouchPhase::Start, 40.0, 40.0)], 0.0, &mut t);
        update(&mut g, &[touch(1, TouchPhase::Move, 90.0, 40.0)], 0.1, &mut t);
        assert_eq!(t.offset.x, 50.0);
        assert_eq!(update(&mut g, &[pointer(false), touch(1, TouchPhase::End, 90.0, 40.0)], 0.2, &mut t).action, None);
        update(&mut g, &[touch(1, TouchPhase::Start, 299.0, 40.0)], 0.3, &mut t);
        assert_eq!(update(&mut g, &[touch(1, TouchPhase::End, 302.0, 40.0)], 0.4, &mut t).action, None);
    }
    #[test]
    fn free_drag_can_pan_board_beyond_viewport_edges() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let press = Event::PointerButton { pos: Pos2::new(40.0, 40.0), button: PointerButton::Primary, pressed: true, modifiers: Default::default() };
        let move_far = Event::PointerMoved(Pos2::new(5_040.0, -4_960.0));
        let release = Event::PointerButton { pos: Pos2::new(5_040.0, -4_960.0), button: PointerButton::Primary, pressed: false, modifiers: Default::default() };
        update(&mut g, &[press], 0.0, &mut t);
        update(&mut g, &[move_far], 0.1, &mut t);
        assert_eq!(t.offset, Vec2::new(5_000.0, -5_000.0));
        assert_eq!(update(&mut g, &[release], 0.2, &mut t).action, None);
    }

    #[test]
    fn ordinary_mouse_click_is_preserved() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let pos = Pos2::new(40.0, 40.0);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        update(&mut g, &[button(true)], 0.0, &mut t);
        assert_eq!(update(&mut g, &[button(false)], 0.1, &mut t).action, Some(GestureAction::Tap { start: pos, end: pos }));
    }
    #[test]
    fn touch_tap_is_emitted_once_with_synthetic_pointer_events() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let pos = Pos2::new(40.0, 40.0);
        let pointer = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        update(&mut g, &[pointer(true), touch(1, TouchPhase::Start, 40.0, 40.0)], 0.0, &mut t);
        assert_eq!(update(&mut g, &[pointer(false), touch(1, TouchPhase::End, 40.0, 40.0)], 0.1, &mut t).action, Some(GestureAction::Tap { start: pos, end: pos }));
        assert_eq!(update(&mut g, &[pointer(false)], 0.2, &mut t).action, None);
    }
    #[test]
    fn third_finger_and_partial_cancel_do_not_rearm_click() {
        let (mut g, mut t) = (GestureState::default(), transform());
        update(&mut g, &[touch(1, TouchPhase::Start, 40.0, 40.0), touch(2, TouchPhase::Start, 80.0, 40.0), touch(3, TouchPhase::Start, 120.0, 40.0)], 0.0, &mut t);
        update(&mut g, &[touch(1, TouchPhase::Cancel, 40.0, 40.0)], 0.1, &mut t);
        update(&mut g, &[touch(2, TouchPhase::Move, 100.0, 40.0)], 0.2, &mut t);
        assert_eq!(t.offset, Vec2::ZERO);
        assert_eq!(update(&mut g, &[touch(2, TouchPhase::End, 100.0, 40.0), touch(3, TouchPhase::End, 120.0, 40.0)], 0.3, &mut t).action, None);
    }
    #[test]
    fn contact_started_outside_viewport_cannot_capture_after_moving_inside() {
        let (mut g, mut t) = (GestureState::default(), transform());
        update(&mut g, &[touch(1, TouchPhase::Start, -2.0, 40.0)], 0.0, &mut t);
        update(&mut g, &[touch(1, TouchPhase::Move, 40.0, 40.0)], 0.1, &mut t);
        assert_eq!(update(&mut g, &[touch(1, TouchPhase::End, 40.0, 40.0)], 0.2, &mut t).action, None);
        assert_eq!(t.offset, Vec2::ZERO);
    }
    #[test]
    fn disabled_long_press_preserves_preview_without_scheduling_overflow() {
        let (mut g, mut t) = (GestureState::default(), transform());
        let frame = g.update(&[touch(1, TouchPhase::Start, 40.0, 40.0)], 0.0, area(), &mut t, f64::MAX);
        assert_eq!(frame.press_pos, Some(Pos2::new(40.0, 40.0)));
        assert_eq!(frame.next_wake, None);
        assert_eq!(frame.action, None);
    }
    #[test]
    fn viewport_change_cancels_old_tap_and_long_press() {
        for viewport in [
            Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 200.0)),
            area().translate(Vec2::new(0.0, 20.0)),
        ] {
            let (mut g, mut t) = (GestureState::default(), transform());
            update(&mut g, &[touch(1, TouchPhase::Start, 40.0, 40.0)], 0.0, &mut t);
            let frame = g.update(&[], 0.5, viewport, &mut t, 0.4);
            assert_eq!(frame.action, None);
            assert_eq!(frame.press_pos, None);
            assert_eq!(frame.next_wake, None);
            assert!(!g.is_active());
            assert_eq!(g.update(&[touch(1, TouchPhase::End, 40.0, 40.0)], 0.6, viewport, &mut t, 0.4).action, None);
            // Stable geometry must allow a fresh gesture, without cancellation loops.
            g.update(&[touch(2, TouchPhase::Start, 40.0, 40.0)], 1.0, viewport, &mut t, 0.4);
            assert!(matches!(g.update(&[touch(2, TouchPhase::End, 40.0, 40.0)], 1.1, viewport, &mut t, 0.4).action, Some(GestureAction::Tap { .. })));
        }
    }
    #[test]
    fn viewport_change_on_release_frame_cancels_touch_and_mouse() {
        let viewport = area().translate(Vec2::new(10.0, 0.0));
        let pos = Pos2::new(40.0, 40.0);
        let mouse = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        for (start, end) in [
            (touch(1, TouchPhase::Start, 40.0, 40.0), touch(1, TouchPhase::End, 40.0, 40.0)),
            (mouse(true), mouse(false)),
        ] {
            let (mut g, mut t) = (GestureState::default(), transform());
            update(&mut g, &[start], 0.0, &mut t);
            assert_eq!(g.update(&[end], 0.1, viewport, &mut t, 0.4).action, None);
            assert_eq!(g.viewport, Some(viewport));
            g.cancel();
            assert_eq!(g.viewport, Some(viewport));
        }
    }
    #[test]
    fn scale_limit_uses_actual_ratio_for_anchor() {
        let mut t = ViewTransform { scale: 3.0, offset: Vec2::ZERO };
        let pos = Pos2::new(90.0, 150.0);
        t.anchor(area().center(), pos, pos, 2.0);
        assert_eq!(t.scale, 5.0);
        assert!((t.offset.x - 40.0).abs() < 0.001);
    }
}

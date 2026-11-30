//! Material 3 Expressive motion for native controls.

use eframe::egui;
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Spec {
    stiffness: f64,
    damping: f64,
}

// Material 3 Expressive uses separate springs for geometry and visual effects.
pub const SPATIAL: Spec = Spec {
    stiffness: 380.0,
    damping: 0.8,
};
pub const FAST_SPATIAL: Spec = Spec {
    stiffness: 800.0,
    damping: 0.6,
};
pub const EFFECTS: Spec = Spec {
    stiffness: 1600.0,
    damping: 1.0,
};

#[derive(Clone, Copy)]
pub struct Spring {
    value: f64,
    velocity: f64,
    target: f64,
    time: f64,
}

impl Spring {
    pub fn new(now: f64, selected: bool) -> Self {
        Self::at(now, f64::from(u8::from(selected)))
    }

    fn at(now: f64, value: f64) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            time: now,
        }
    }

    pub fn moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    pub fn sample(&mut self, now: f64, selected: bool, spec: Spec) -> f32 {
        self.sample_target(now, f64::from(u8::from(selected)), spec)
    }

    fn sample_target(&mut self, now: f64, target: f64, spec: Spec) -> f32 {
        let dt = (now - self.time).clamp(0.0, 1.0);
        self.time = now;
        if dt > 0.0 && self.moving() {
            // Sample the current trajectory before retargeting. This preserves
            // position and velocity when an animation is interrupted.
            let offset = self.value - self.target;
            let frequency = spec.stiffness.sqrt();
            let damping = frequency * spec.damping;
            let decay = (-damping * dt).exp();
            let slope = self.velocity + damping * offset;
            let (position, derivative) = if spec.damping == 1.0 {
                (offset + slope * dt, slope)
            } else {
                let angular = (spec.stiffness - damping * damping).sqrt();
                let (sine, cosine) = (angular * dt).sin_cos();
                let amplitude = slope / angular;
                (
                    offset * cosine + amplitude * sine,
                    angular * (amplitude * cosine - offset * sine),
                )
            };
            self.value = self.target + decay * position;
            self.velocity = decay * (derivative - damping * position);
        }
        self.target = target;
        // The controls use short travel distances. Settle once the remaining
        // change is subpixel and the control is barely moving.
        if (self.value - target).abs() < 0.005 && self.velocity.abs() < 0.12 {
            self.value = target;
            self.velocity = 0.0;
        }
        self.value as f32
    }
}

#[derive(Default)]
pub struct ModalMotion {
    springs: Option<[Spring; 2]>,
    closing: bool,
}

pub struct ModalFrame {
    pub position: f32,
    pub opacity: f32,
    pub moving: bool,
}

impl ModalMotion {
    pub fn opening(&self) -> bool {
        self.springs.is_none()
    }

    pub fn closing(&self) -> bool {
        self.closing
    }

    pub fn close(&mut self, now: f64) {
        self.closing = true;
        self.sample(now);
    }

    pub fn sample(&mut self, now: f64) -> ModalFrame {
        let [position, opacity] = self
            .springs
            .get_or_insert_with(|| [Spring::new(now, false); 2]);
        ModalFrame {
            position: position.sample(now, !self.closing, SPATIAL),
            opacity: opacity.sample(now, !self.closing, EFFECTS).clamp(0.0, 1.0),
            moving: position.moving() || opacity.moving(),
        }
    }
}

pub fn selection(ctx: &egui::Context, id: egui::Id, selected: bool, spec: Spec) -> f32 {
    position(ctx, id, Some(f32::from(u8::from(selected))), spec)
}

pub fn position(ctx: &egui::Context, id: egui::Id, target: Option<f32>, spec: Spec) -> f32 {
    let now = ctx.input(|input| input.time);
    let (value, moving) = ctx.data_mut(|data| {
        let target = target.map(f64::from);
        let spring =
            data.get_temp_mut_or_insert_with(id, || Spring::at(now, target.unwrap_or(0.0)));
        let value = spring.sample_target(now, target.unwrap_or(spring.target), spec);
        (value, spring.moving())
    });
    if moving {
        ctx.request_repaint();
    }
    value
}

pub fn press_radius(
    ctx: &egui::Context,
    response: &egui::Response,
    resting: f32,
    pressed: f32,
) -> u8 {
    let progress = selection(
        ctx,
        response.id.with("pressed-shape"),
        response.is_pointer_button_down_on(),
        FAST_SPATIAL,
    );
    egui::lerp(resting..=pressed, progress).round() as u8
}

pub fn decoration_time(ctx: &egui::Context) -> f64 {
    let (time, delay) = ctx.input(|input| {
        (
            input.time,
            (input.viewport().minimized != Some(true))
                .then(|| Duration::from_millis(33) + Duration::from_secs_f32(input.predicted_dt)),
        )
    });
    if let Some(delay) = delay {
        ctx.request_repaint_after(delay);
    }
    time
}

pub fn decoration_angle(time: f64, turn_seconds: f64) -> f32 {
    (time.rem_euclid(turn_seconds.abs()) / turn_seconds) as f32 * std::f32::consts::TAU
}

pub fn repaint_loading(ctx: &egui::Context) {
    const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
    let predicted = ctx.input(|input| {
        (input.viewport().minimized != Some(true))
            .then(|| Duration::from_secs_f32(input.predicted_dt))
    });
    let Some(predicted) = predicted else { return };
    // egui subtracts the predicted frame time from repaint delays.
    ctx.request_repaint_after(FRAME_INTERVAL + predicted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorative_rotation_loops_in_both_directions() {
        let quarter_turn = std::f32::consts::FRAC_PI_2;
        assert_eq!(decoration_angle(13.0, 52.0), quarter_turn);
        assert_eq!(decoration_angle(11.0, -44.0), -quarter_turn);
        assert_eq!(decoration_angle(65.0, 52.0), quarter_turn);
        assert_eq!(decoration_angle(55.0, -44.0), -quarter_turn);
    }

    #[test]
    fn frame_rate_does_not_change_spring_position() {
        for spec in [EFFECTS, SPATIAL, FAST_SPATIAL] {
            let position_at = |rate| {
                let mut spring = Spring::new(0.0, false);
                for frame in 0..=rate / 6 {
                    spring.sample(f64::from(frame) / f64::from(rate), true, spec);
                }
                spring.value
            };
            assert!((position_at(60) - position_at(180)).abs() < 1e-8);
        }
    }

    #[test]
    fn retargeting_keeps_momentum_and_stops_redrawing_after_settling() {
        let mut spring = Spring::new(0.0, false);
        spring.sample(0.0, true, SPATIAL);
        let middle = spring.sample(0.08, true, SPATIAL);
        let velocity = spring.velocity;
        assert!((0.0..1.0).contains(&middle));
        assert_eq!(spring.sample(0.08, false, SPATIAL), middle);
        assert_eq!(spring.velocity, velocity);
        assert!(spring.moving());
        assert_eq!(spring.sample(0.8, false, SPATIAL), 0.0);
        assert!(!spring.moving());
    }
}

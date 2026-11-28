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
        let value = f64::from(u8::from(selected));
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

    pub fn sample(&mut self, now: f64, selected: bool, spec: Spec, reduced: bool) -> f32 {
        let dt = (now - self.time).clamp(0.0, 1.0);
        self.time = now;
        let target = f64::from(u8::from(selected));
        if reduced {
            *self = Self::new(now, selected);
            return self.value as f32;
        }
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
        self.sample(now, false);
    }

    pub fn sample(&mut self, now: f64, reduced: bool) -> ModalFrame {
        let [position, opacity] = self
            .springs
            .get_or_insert_with(|| [Spring::new(now, false); 2]);
        ModalFrame {
            position: position.sample(now, !self.closing, SPATIAL, reduced),
            opacity: opacity
                .sample(now, !self.closing, EFFECTS, reduced)
                .clamp(0.0, 1.0),
            moving: position.moving() || opacity.moving(),
        }
    }
}

pub fn selection(
    ctx: &egui::Context,
    id: egui::Id,
    selected: bool,
    spec: Spec,
    reduced: bool,
) -> f32 {
    let now = ctx.input(|input| input.time);
    let (value, moving) = ctx.data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(id, || Spring::new(now, selected));
        (spring.sample(now, selected, spec, reduced), spring.moving())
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
    reduced: bool,
) -> u8 {
    let progress = selection(
        ctx,
        response.id.with("pressed-shape"),
        response.is_pointer_button_down_on(),
        FAST_SPATIAL,
        reduced,
    );
    egui::lerp(resting..=pressed, progress).round() as u8
}

pub fn repaint_loading(ctx: &egui::Context) {
    const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
    let predicted = ctx.input(|input| Duration::from_secs_f32(input.predicted_dt));
    // egui subtracts the predicted frame time from repaint delays.
    ctx.request_repaint_after(FRAME_INTERVAL + predicted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rate_does_not_change_spring_position() {
        for spec in [EFFECTS, SPATIAL, FAST_SPATIAL] {
            let position_at = |rate| {
                let mut spring = Spring::new(0.0, false);
                for frame in 0..=rate / 6 {
                    spring.sample(f64::from(frame) / f64::from(rate), true, spec, false);
                }
                spring.value
            };
            assert!((position_at(60) - position_at(180)).abs() < 1e-8);
        }
    }

    #[test]
    fn retargeting_keeps_momentum_and_stops_redrawing_after_settling() {
        let mut spring = Spring::new(0.0, false);
        spring.sample(0.0, true, SPATIAL, false);
        let middle = spring.sample(0.08, true, SPATIAL, false);
        let velocity = spring.velocity;
        assert!((0.0..1.0).contains(&middle));
        assert_eq!(spring.sample(0.08, false, SPATIAL, false), middle);
        assert_eq!(spring.velocity, velocity);
        assert!(spring.moving());
        assert_eq!(spring.sample(0.8, false, SPATIAL, false), 0.0);
        assert!(!spring.moving());
        assert_eq!(spring.sample(0.81, true, SPATIAL, true), 1.0);
        assert!(!spring.moving());
    }
}

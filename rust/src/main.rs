#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    AllRed,
    RedYellow,
    Green,
    Yellow,
}

impl Phase {
    pub fn code(self) -> i32 {
        match self {
            Phase::AllRed => 0,
            Phase::RedYellow => 1,
            Phase::Green => 2,
            Phase::Yellow => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Day,
    Night,
}

impl Mode {
    pub fn threshold_cm(self) -> i32 {
        match self {
            Mode::Day => 25,
            Mode::Night => 40,
        }
    }

    pub fn green_ticks(self) -> i32 {
        match self {
            Mode::Day => 12,
            Mode::Night => 6,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LightSet {
    pub id: i32,
    pub vehicle: Phase,
    pub ped_straight_green: bool,
    pub ped_left_green: bool,
}

impl LightSet {
    pub fn default_red(id: i32) -> Self {
        Self {
            id,
            vehicle: Phase::AllRed,
            ped_straight_green: false,
            ped_left_green: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TransitionEvent {
    pub tick: i64,
    pub active_lane: i32,
    pub phase_code: i32,
    pub night_mode: bool,
}

pub fn check_safety(lights: &[LightSet; 4]) -> bool {
    let mut greens = 0;
    for l in lights {
        if l.vehicle == Phase::Green {
            greens += 1;
            if l.ped_straight_green {
                return false;
            }
        }
    }
    greens <= 1
}

pub fn select_next_lane(sensors_cm: &[i32; 4], threshold: i32, manual_override: i32, current: i32) -> i32 {
    if manual_override == 1 {
        return 0;
    }
    if manual_override == 2 {
        return 1;
    }
    for i in 0..4 {
        let idx = ((current + 1 + i) % 4) as usize;
        if sensors_cm[idx] > 0 && sensors_cm[idx] <= threshold {
            return idx as i32;
        }
    }
    (current + 1) % 4
}

pub fn run_simulation(total_ticks: i64) -> (usize, i64, i64) {
    let mut lights = [
        LightSet::default_red(1),
        LightSet::default_red(2),
        LightSet::default_red(3),
        LightSet::default_red(4),
    ];

    let mut log: Vec<TransitionEvent> = Vec::new();
    let mut mode = Mode::Day;
    let mut active_lane: i32 = 0;
    let mut active_phase = Phase::AllRed;
    let mut timer: i32 = 0;
    let mut safety_violations: i64 = 0;
    let mut green_cycles: i64 = 0;
    let mut rng: i64 = 123456789;

    for tick in 0..total_ticks {
        if tick > 0 && tick % 50_000 == 0 {
            mode = match mode {
                Mode::Day => Mode::Night,
                Mode::Night => Mode::Day,
            };
        }

        let mut sensors = [0i32; 4];
        for s in &mut sensors {
            rng = (rng.wrapping_mul(1103515245).wrapping_add(12345)) & 2147483647;
            *s = ((rng % 95) + 5) as i32;
        }

        let manual = if tick % 10_000 == 333 {
            1
        } else if tick % 10_000 == 777 {
            2
        } else {
            0
        };
        let threshold = mode.threshold_cm();
        let green_dur = mode.green_ticks();

        timer += 1;
        let mut transitioned = false;

        match active_phase {
            Phase::AllRed if timer >= 2 => {
                active_lane = select_next_lane(&sensors, threshold, manual, active_lane);
                active_phase = Phase::RedYellow;
                timer = 0;
                transitioned = true;
            }
            Phase::RedYellow if timer >= 2 => {
                active_phase = Phase::Green;
                timer = 0;
                green_cycles += 1;
                transitioned = true;
            }
            Phase::Green if timer >= green_dur => {
                active_phase = Phase::Yellow;
                timer = 0;
                transitioned = true;
            }
            Phase::Yellow if timer >= 3 => {
                active_phase = Phase::AllRed;
                timer = 0;
                transitioned = true;
            }
            _ => {}
        }

        for (i, l) in lights.iter_mut().enumerate() {
            if i as i32 == active_lane {
                l.vehicle = active_phase;
                l.ped_straight_green = false;
                l.ped_left_green = active_phase == Phase::Green;
            } else {
                l.vehicle = Phase::AllRed;
                l.ped_straight_green = active_phase != Phase::Green;
                l.ped_left_green = false;
            }
        }

        if !check_safety(&lights) {
            safety_violations += 1;
        }

        if transitioned {
            log.push(TransitionEvent {
                tick,
                active_lane: active_lane + 1,
                phase_code: active_phase.code(),
                night_mode: mode == Mode::Night,
            });
        }
    }

    (log.len(), green_cycles, safety_violations)
}

fn main() {
    let total_ticks: i64 = 1_000_000;
    let (transitions, green_cycles, safety_violations) = run_simulation(total_ticks);
    println!(
        "Traffic-Light [Rust]  ticks={} transitions={} green_cycles={} safety_violations={}",
        total_ticks, transitions, green_cycles, safety_violations
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_has_zero_safety_violations() {
        let (transitions, green_cycles, violations) = run_simulation(100_000);
        assert!(transitions > 10_000);
        assert!(green_cycles > 2_500);
        assert_eq!(violations, 0);
    }

    #[test]
    fn safety_checker_catches_conflicting_greens() {
        let mut lights = [
            LightSet::default_red(1),
            LightSet::default_red(2),
            LightSet::default_red(3),
            LightSet::default_red(4),
        ];
        lights[0].vehicle = Phase::Green;
        lights[2].vehicle = Phase::Green;
        assert!(!check_safety(&lights));
    }
}

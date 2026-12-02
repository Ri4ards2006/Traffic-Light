//! Typestate Traffic-Light Finite State Machine.
//!
//! Invalid transitions (such as jumping directly from `AllRed` to `Green`, or
//! from `Green` directly to `AllRed` skipping `Yellow`) are rejected at compile time:
//!
//! ```compile_fail
//! use traffic_light_typestate::{AllRed, Intersection};
//! let inter: Intersection<AllRed> = Intersection::new(0);
//! // Compile error: `Intersection<AllRed>` has no method `to_green()`!
//! let _illegal = inter.to_green();
//! ```
//!
//! ```compile_fail
//! use traffic_light_typestate::{AllRed, Intersection};
//! let green = Intersection::<AllRed>::new(0).to_red_yellow(1).to_green();
//! // Compile error: `Intersection<Green>` cannot jump directly to `to_all_red()`!
//! let _illegal = green.to_all_red();
//! ```

use core::marker::PhantomData;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllRed;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedYellow;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Green;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yellow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Day,
    Night,
}

impl Mode {
    pub const fn threshold_cm(self) -> i32 {
        match self {
            Mode::Day => 25,
            Mode::Night => 40,
        }
    }

    pub const fn green_ticks(self) -> i32 {
        match self {
            Mode::Day => 12,
            Mode::Night => 6,
        }
    }
}

/// Compile-time state-checked intersection controller.
#[derive(Debug, Clone, Copy)]
pub struct Intersection<S> {
    pub active_lane: u8,
    _state: PhantomData<S>,
}

impl Intersection<AllRed> {
    pub const fn new(active_lane: u8) -> Self {
        Self {
            active_lane,
            _state: PhantomData,
        }
    }

    pub const fn to_red_yellow(self, next_lane: u8) -> Intersection<RedYellow> {
        Intersection {
            active_lane: next_lane % 4,
            _state: PhantomData,
        }
    }
}

impl Intersection<RedYellow> {
    pub const fn to_green(self) -> Intersection<Green> {
        Intersection {
            active_lane: self.active_lane,
            _state: PhantomData,
        }
    }
}

impl Intersection<Green> {
    pub const fn to_yellow(self) -> Intersection<Yellow> {
        Intersection {
            active_lane: self.active_lane,
            _state: PhantomData,
        }
    }
}

impl Intersection<Yellow> {
    pub const fn to_all_red(self) -> Intersection<AllRed> {
        Intersection {
            active_lane: self.active_lane,
            _state: PhantomData,
        }
    }
}

/// Runtime wrapper over the Typestate transitions so every step is still proven valid.
#[derive(Debug, Clone, Copy)]
pub enum DynamicIntersection {
    AllRed(Intersection<AllRed>),
    RedYellow(Intersection<RedYellow>),
    Green(Intersection<Green>),
    Yellow(Intersection<Yellow>),
}

impl DynamicIntersection {
    pub const fn new() -> Self {
        Self::AllRed(Intersection::new(0))
    }

    pub const fn active_lane(&self) -> u8 {
        match self {
            Self::AllRed(s) => s.active_lane,
            Self::RedYellow(s) => s.active_lane,
            Self::Green(s) => s.active_lane,
            Self::Yellow(s) => s.active_lane,
        }
    }

    pub const fn phase_code(&self) -> u8 {
        match self {
            Self::AllRed(_) => 0,
            Self::RedYellow(_) => 1,
            Self::Green(_) => 2,
            Self::Yellow(_) => 3,
        }
    }

    pub const fn phase_name(&self) -> &'static str {
        match self {
            Self::AllRed(_) => "ALL_RED",
            Self::RedYellow(_) => "RED_YELLOW",
            Self::Green(_) => "GREEN",
            Self::Yellow(_) => "YELLOW",
        }
    }
}

impl Default for DynamicIntersection {
    fn default() -> Self {
        Self::new()
    }
}

pub fn select_next_lane(
    sensors_cm: &[i32; 4],
    threshold: i32,
    manual_override: i32,
    current: u8,
) -> u8 {
    if manual_override == 1 {
        return 0;
    }
    if manual_override == 2 {
        return 1;
    }
    for i in 0..4u8 {
        let idx = ((current + 1 + i) % 4) as usize;
        if sensors_cm[idx] > 0 && sensors_cm[idx] <= threshold {
            return idx as u8;
        }
    }
    (current + 1) % 4
}

pub fn crc32_bytes(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc ^ 0xFFFF_FFFF
}

/// Runs the exact 1,000,000-tick parity workload matching `goose/traffic_light.goose` & `rust/src/main.rs`.
pub fn run_parity_sim(total_ticks: i64) -> (u64, u64, u32) {
    let mut state = DynamicIntersection::new();
    let mut mode = Mode::Day;
    let mut timer: i32 = 0;
    let mut transitions: u64 = 0;
    let mut green_cycles: u64 = 0;
    let mut rng: i64 = 123456789;
    let mut trace_hash_buf = Vec::with_capacity(4096);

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
        timer += 1;

        let mut transitioned = false;
        state = match state {
            DynamicIntersection::AllRed(s) if timer >= 2 => {
                let next = select_next_lane(&sensors, mode.threshold_cm(), manual, s.active_lane);
                timer = 0;
                transitioned = true;
                DynamicIntersection::RedYellow(s.to_red_yellow(next))
            }
            DynamicIntersection::RedYellow(s) if timer >= 2 => {
                timer = 0;
                green_cycles += 1;
                transitioned = true;
                DynamicIntersection::Green(s.to_green())
            }
            DynamicIntersection::Green(s) if timer >= mode.green_ticks() => {
                timer = 0;
                transitioned = true;
                DynamicIntersection::Yellow(s.to_yellow())
            }
            DynamicIntersection::Yellow(s) if timer >= 3 => {
                timer = 0;
                transitioned = true;
                DynamicIntersection::AllRed(s.to_all_red())
            }
            other => other,
        };

        if transitioned {
            transitions += 1;
            if trace_hash_buf.len() < 4096 {
                trace_hash_buf.push((state.active_lane() << 4) | state.phase_code());
            }
        }
    }
    (transitions, green_cycles, crc32_bytes(&trace_hash_buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typestate_valid_cycle_compiles_and_matches_golden_parity() {
        let (transitions, green_cycles, trace_crc) = run_parity_sim(1_000_000);
        // Exact match with Goose (`goose/traffic_light.goose`) and Arduino/Rust baseline!
        assert_eq!(transitions, 259_119);
        assert_eq!(green_cycles, 64_780);
        let summary = format!("ticks=1000000\ntransitions={transitions}\ngreen_cycles={green_cycles}\ntrace_crc32=0x{trace_crc:08x}\n");
        let golden = std::fs::read_to_string("../tests/golden/traffic_light_parity.txt").unwrap();
        assert_eq!(summary, golden);
    }
}

// Traffic-Light 4-Way Intersection FSM — Goose Rewrite
// Zero-heap, memory-safe rewrite of Richard's Arduino Traffic-Light controller
// (4 vehicle sets, 4 pedestrian sets, 4 ultrasonic HC-SR04 sensors, Day/Night mode,
// manual overrides, safety invariant checks, and 1M-tick simulation on Goose data stacks).

enum Phase {
    AllRed,
    RedYellow,
    Green,
    Yellow,
}

enum Mode {
    Day,
    Night,
}

struct LightSet {
    id: i32,
    vehicle: Phase,
    ped_straight_green: bool,
    ped_left_green: bool,
}

struct TransitionEvent {
    tick: i64,
    active_lane: i32,
    phase_code: i32,
    night_mode: bool,
}

fn phase_code(p: Phase) -> i32 {
    match p {
        AllRed => 0,
        RedYellow => 1,
        Green => 2,
        Yellow => 3,
    }
}

fn is_green(p: Phase) -> bool {
    match p {
        Green => true,
        _ => false,
    }
}

fn mode_threshold_cm(m: Mode) -> i32 {
    match m {
        Day => 25,
        Night => 40,
    }
}

fn mode_green_ticks(m: Mode) -> i32 {
    match m {
        Day => 12,
        Night => 6,
    }
}

fn is_night(m: Mode) -> bool {
    match m {
        Night => true,
        _ => false,
    }
}

fn make_default_light(id: i32) -> LightSet {
    return LightSet {
        id: id,
        vehicle: Phase.AllRed,
        ped_straight_green: false,
        ped_left_green: false,
    };
}

// Safety invariant: at most one lane may have a green vehicle light at any instant.
fn check_safety(lights: LightSet[:]) -> bool {
    var greens: i32 = 0;
    for l in lights {
        if is_green(l.vehicle) {
            greens += 1;
            // Pedestrians crossing the active vehicle lane must never be green simultaneously.
            if l.ped_straight_green {
                return false;
            }
        }
    }
    return greens <= 1;
}

fn select_next_lane(sensors_cm: i32[:], threshold: i32, manual_override: i32, current: i32) -> i32 {
    if manual_override == 1 { return 0; }
    if manual_override == 2 { return 1; }
    for i in 4 {
        let idx = ((current + 1 + (i as i32)) % 4) as i64;
        if sensors_cm[idx] > 0 && sensors_cm[idx] <= threshold {
            return idx as i32;
        }
    }
    return (current + 1) % 4;
}

fn main() {
    var lights: LightSet[..4] = [
        make_default_light(1),
        make_default_light(2),
        make_default_light(3),
        make_default_light(4),
    ];

    // Grow-only Goose data stack recording every phase transition (zero heap allocations!)
    var log: TransitionEvent[>..] = [];

    var mode = Mode.Day;
    var active_lane: i32 = 0;
    var active_phase = Phase.AllRed;
    var timer: i32 = 0;
    var safety_violations: i64 = 0;
    var green_cycles: i64 = 0;

    let total_ticks: i64 = 1000000;
    var rng: i64 = 123456789;

    for tick in total_ticks {
        // Toggle Day/Night mode every 50,000 ticks
        if tick > 0 && tick % 50000 == 0 {
            mode = if is_night(mode) { Mode.Day } else { Mode.Night };
        }

        // Deterministic LCG ultrasonic sensor distances (5..100 cm)
        var sensors: i32[..4] = [0, 0, 0, 0];
        for s in 4 {
            rng = (rng * 1103515245 + 12345) & 2147483647;
            sensors[s] = ((rng % 95) + 5) as i32;
        }

        let manual: i32 = if tick % 10000 == 333 { 1 } else { if tick % 10000 == 777 { 2 } else { 0 } };
        let threshold = mode_threshold_cm(mode);
        let green_dur = mode_green_ticks(mode);

        timer += 1;
        var transitioned = false;

        match active_phase {
            AllRed => {
                if timer >= 2 {
                    active_lane = select_next_lane(sensors, threshold, manual, active_lane);
                    active_phase = Phase.RedYellow;
                    timer = 0;
                    transitioned = true;
                }
            },
            RedYellow => {
                if timer >= 2 {
                    active_phase = Phase.Green;
                    timer = 0;
                    green_cycles += 1;
                    transitioned = true;
                }
            },
            Green => {
                if timer >= green_dur {
                    active_phase = Phase.Yellow;
                    timer = 0;
                    transitioned = true;
                }
            },
            Yellow => {
                if timer >= 3 {
                    active_phase = Phase.AllRed;
                    timer = 0;
                    transitioned = true;
                }
            },
        }

        // Apply outputs to all 4 light sets
        for i in 4 {
            if (i as i32) == active_lane {
                lights[i].vehicle = active_phase;
                lights[i].ped_straight_green = false;
                lights[i].ped_left_green = is_green(active_phase);
            } else {
                lights[i].vehicle = Phase.AllRed;
                lights[i].ped_straight_green = !is_green(active_phase);
                lights[i].ped_left_green = false;
            }
        }

        if !check_safety(lights) {
            safety_violations += 1;
        }

        if transitioned {
            log.push(TransitionEvent {
                tick: tick,
                active_lane: active_lane + 1,
                phase_code: phase_code(active_phase),
                night_mode: is_night(mode),
            });
        }
    }

    print("Traffic-Light [Goose] ticks=", total_ticks,
          " transitions=", log.len,
          " green_cycles=", green_cycles,
          " safety_violations=", safety_violations);
}

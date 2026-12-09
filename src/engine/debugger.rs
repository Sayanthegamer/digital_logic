use super::peripherals::{PeripheralKind, read_bits_from_gates};
use super::simulator::Simulator;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BreakpointCondition {
    /// Fires when the specified ROM or RAM peripheral accesses `addr`.
    PeripheralAddress { comp_id: usize, addr: usize },
    /// Fires when the watched gates (LSB-first) decode to `expected`.
    GateBusEquals { gates: Vec<usize>, expected: u32 },
    /// Fires when `sim_tick_counter == target_tick`.
    TickCount(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breakpoint {
    pub id: usize,
    pub enabled: bool,
    pub label: String,
    pub condition: BreakpointCondition,
    pub hit_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watchpoint {
    pub id: usize,
    pub label: String,
    pub comp_id: usize,
    /// LSB-first gate indices sampled from `Simulator::nodes.states`.
    pub gates: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugStopEvent {
    pub breakpoint_id: Option<usize>,
    pub reason: String,
    pub tick: u64,
}

#[derive(Clone, Debug, Default)]
pub struct DebuggerState {
    pub breakpoints: Vec<Breakpoint>,
    pub watchpoints: Vec<Watchpoint>,
    pub last_stop: Option<DebugStopEvent>,
    next_id: usize,
}

impl DebuggerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_breakpoint(
        &mut self,
        label: impl Into<String>,
        condition: BreakpointCondition,
    ) -> usize {
        self.next_id += 1;
        let id = self.next_id;
        self.breakpoints.push(Breakpoint {
            id,
            enabled: true,
            label: label.into(),
            condition,
            hit_count: 0,
        });
        id
    }

    pub fn remove_breakpoint(&mut self, id: usize) {
        self.breakpoints.retain(|b| b.id != id);
    }

    pub fn add_watchpoint(
        &mut self,
        label: impl Into<String>,
        comp_id: usize,
        gates: Vec<usize>,
    ) -> usize {
        self.next_id += 1;
        let id = self.next_id;
        self.watchpoints.push(Watchpoint {
            id,
            label: label.into(),
            comp_id,
            gates,
        });
        id
    }

    pub fn remove_watchpoint(&mut self, id: usize) {
        self.watchpoints.retain(|w| w.id != id);
    }

    #[inline]
    pub fn has_enabled_breakpoints(&self) -> bool {
        self.breakpoints.iter().any(|b| b.enabled)
    }

    /// Evaluates a watchpoint against raw gate states, returning `(value, width_bits, has_unknown)`.
    pub fn eval_watchpoint_states(states: &[u8], gates: &[usize]) -> (u32, usize, bool) {
        let mut val = 0u32;
        let mut has_unknown = false;
        let width = gates.len().min(32);
        for (bit, &g) in gates.iter().take(width).enumerate() {
            let st = states.get(g).copied().unwrap_or(0b00);
            match st {
                0b10 => val |= 1u32 << bit,
                0b01 => {}
                _ => has_unknown = true,
            }
        }
        (val, width, has_unknown)
    }

    /// Checks all enabled breakpoints against the current simulator state.
    /// Returns `Some(DebugStopEvent)` on the first triggered breakpoint.
    pub fn check_breakpoints(&mut self, sim: &Simulator, tick: u64) -> Option<DebugStopEvent> {
        for bp in &mut self.breakpoints {
            if !bp.enabled {
                continue;
            }
            let hit = match &bp.condition {
                BreakpointCondition::PeripheralAddress { comp_id, addr } => {
                    sim.peripherals
                        .iter()
                        .find(|p| p.visual_id == *comp_id)
                        .and_then(|p| match &p.kind {
                            PeripheralKind::Rom { last_addr, .. }
                            | PeripheralKind::Ram { last_addr, .. } => *last_addr,
                            _ => None,
                        })
                        == Some(*addr)
                }
                BreakpointCondition::GateBusEquals { gates, expected } => {
                    if gates.is_empty() {
                        false
                    } else {
                        let actual = read_bits_from_gates(&sim.nodes.states, gates);
                        actual == *expected
                    }
                }
                BreakpointCondition::TickCount(target) => tick == *target,
            };

            if hit {
                bp.hit_count += 1;
                let ev = DebugStopEvent {
                    breakpoint_id: Some(bp.id),
                    reason: format!("Breakpoint '{}' hit at tick {}", bp.label, tick),
                    tick,
                };
                self.last_stop = Some(ev.clone());
                return Some(ev);
            }
        }
        None
    }
}

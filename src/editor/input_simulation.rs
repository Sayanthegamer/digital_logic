use super::Editor;
use crate::engine::worker::SimCommand;

impl Editor {
    pub fn sync_worker_controls(&mut self) {
        let Some(ref worker) = self.engine.worker else {
            return;
        };
        if self.engine.last_sent_playing != Some(self.engine.is_playing) {
            worker.send(SimCommand::SetPlaying(self.engine.is_playing));
            self.engine.last_sent_playing = Some(self.engine.is_playing);
        }
        let target_limit_hz: Option<u32> = if self.engine.sim_speed_tps >= 2_500_000.0 {
            None
        } else {
            Some(self.engine.sim_speed_tps.round().clamp(1.0, 2_500_000.0) as u32)
        };
        if self.engine.last_sent_ticks_per_frame != Some(self.engine.ticks_per_frame) {
            worker.send(SimCommand::SetTicksPerFrame(self.engine.ticks_per_frame));
            self.engine.last_sent_ticks_per_frame = Some(self.engine.ticks_per_frame);
        }
        if self.engine.last_sent_speed_limit_hz != Some(target_limit_hz) {
            worker.send(SimCommand::SetSpeedLimit(target_limit_hz));
            self.engine.last_sent_speed_limit_hz = Some(target_limit_hz);
        }
        if self.engine.last_sent_execution_mode != Some(self.engine.execution_mode) {
            worker.send(SimCommand::SetExecutionMode(self.engine.execution_mode));
            self.engine.last_sent_execution_mode = Some(self.engine.execution_mode);
        }
    }

    pub fn run_simulation_ticks(&mut self) {
        if self.engine.worker.is_some() {
            self.sync_worker_controls();
            if let Some(snap) = self
                .engine
                .worker
                .as_ref()
                .and_then(|w| w.latest_snapshot())
            {
                self.engine.sim_tick_counter = snap.sim_tick_counter as usize;
                self.engine.propagation_error = snap.propagation_error.clone();
                if snap.debug_stop.is_some() && self.engine.is_playing {
                    self.engine.is_playing = false;
                    self.engine.last_sent_playing = Some(false);
                }
                self.engine.latest_snapshot = Some(snap);
            }
            return;
        }

        if self.engine.is_playing {
            for _ in 0..self.engine.ticks_per_frame {
                self.engine.sim_tick_counter = self.engine.sim_tick_counter.wrapping_add(1);

                for clock in &mut self.engine.active_clocks {
                    clock.counter += 1;
                    let half_period = (clock.period / 2).max(1);
                    if clock.counter >= half_period {
                        clock.counter = 0;
                        let current_state = self.engine.simulator.get_state(clock.gate_idx);
                        self.engine
                            .simulator
                            .set_input(clock.gate_idx, !current_state);
                    }
                }

                let budget_multiplier = 100;
                match self.engine.simulator.propagate_events(budget_multiplier) {
                    Ok(_) => self.engine.propagation_error = None,
                    Err(e) => {
                        self.engine.propagation_error = Some(e);
                        break;
                    }
                }

                if !self.engine.pinned_probes.is_empty() {
                    let vals: Vec<u8> = self
                        .engine
                        .pinned_probes
                        .iter()
                        .map(|p| self.engine.simulator.get_raw_state(p.gate_idx))
                        .collect();
                    if self.engine.local_probe_history.len() >= 512 {
                        self.engine.local_probe_history.pop_front();
                    }
                    self.engine
                        .local_probe_history
                        .push_back((self.engine.sim_tick_counter as u64, vals));
                }
            }
        }
    }

    pub fn update_resolution_revert_timer(&mut self) {
        if let Some(mut timer) = self.ui.resolution_revert_timer {
            timer -= self.ui.frame_dt;
            if timer <= 0.0 {
                self.ui.is_fullscreen = self.ui.prev_is_fullscreen;
                self.ui.resolution_idx = self.ui.prev_resolution_idx;
                self.ui.temp_is_fullscreen = self.ui.prev_is_fullscreen;
                self.ui.temp_resolution_idx = self.ui.prev_resolution_idx;

                let resolutions = &[
                    (800, 600),
                    (1024, 768),
                    (1280, 720),
                    (1600, 900),
                    (1920, 1080),
                ];
                let r = resolutions[self.ui.resolution_idx.min(resolutions.len() - 1)];
                self.ui
                    .pending_viewport_commands
                    .push(egui::ViewportCommand::Fullscreen(self.ui.is_fullscreen));
                if !self.ui.is_fullscreen {
                    self.ui
                        .pending_viewport_commands
                        .push(egui::ViewportCommand::InnerSize(egui::vec2(
                            r.0 as f32, r.1 as f32,
                        )));
                }

                self.ui.resolution_revert_timer = None;
                self.save_current_settings();
            } else {
                self.ui.resolution_revert_timer = Some(timer);
            }
        }
    }
}

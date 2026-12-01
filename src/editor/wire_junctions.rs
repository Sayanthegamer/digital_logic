use crate::editor::drawing_shapes::draw_circle_filled;
use crate::editor::math::{Color, Rect, Vec2};
use crate::engine::ComponentType;

use super::Editor;
use super::theme;
use super::types::VisualConnection;

/// The type of wire intersection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JunctionType {
    /// Wires are electrically connected at this point (shared endpoint / branch).
    Connected,
    /// Wires merely cross without connection.
    Crossing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalSeg {
    pub ideal_x: f32,
    pub y_min: f32,
    pub y_max: f32,
}

#[derive(Debug, Clone)]
pub struct WireIntersection {
    pub point: Vec2,
    pub junction_type: JunctionType,
    pub primary_conn: VisualConnection,
    pub lower_conn: Option<VisualConnection>,
    pub upper_conn: Option<VisualConnection>,
    /// Direction of the "upper" wire at this crossing (for drawing the bridge arc).
    /// Only meaningful for Crossing type. true = horizontal upper wire, false = vertical.
    pub upper_horizontal: bool,
    pub lower_color: Color,
    pub lower_thickness: f32,
    pub upper_color: Color,
    pub upper_thickness: f32,
}

/// A wire segment with an associated connection identity.
#[derive(Debug, Clone)]
pub struct IdentifiedSegment {
    pub a: Vec2,
    pub b: Vec2,
    pub conn_idx: usize,
    pub seg_id: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct RouteInputWire {
    pub conn: VisualConnection,
    pub src_pos: Vec2,
    pub tgt_pos: Vec2,
    pub manual_nudge: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct RouteObstacle {
    pub id: usize,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

pub(crate) struct RouteOutput {
    pub offsets: std::collections::HashMap<VisualConnection, f32>,
    pub detours: std::collections::HashMap<VisualConnection, f32>,
}

/// Shared pure orthogonal corridor router + obstacle detour solver used identically by
/// `MainCanvas` and `InspectionCache`.
pub(crate) fn compute_routed_wires_pure(
    inputs: &[RouteInputWire],
    obstacles: &[RouteObstacle],
) -> RouteOutput {
    #[derive(Clone)]
    struct RoutedConn {
        conn: VisualConnection,
        src_pos: Vec2,
        tgt_pos: Vec2,
        manual_nudge: f32,
        ideal_x: f32,
        y_min: f32,
        y_max: f32,
        src_y: f32,
        tgt_y: f32,
    }

    let mut conn_data = Vec::with_capacity(inputs.len());
    for item in inputs {
        let (ideal_x, y_min, y_max) = if item.tgt_pos.x >= item.src_pos.x + 20.0 {
            (
                item.src_pos.x + (item.tgt_pos.x - item.src_pos.x) * 0.5,
                item.src_pos.y.min(item.tgt_pos.y),
                item.src_pos.y.max(item.tgt_pos.y),
            )
        } else {
            let stub_src = item.src_pos.x + 22.0;
            let mut mid_y = item.src_pos.y + (item.tgt_pos.y - item.src_pos.y) * 0.5;
            if (item.tgt_pos.y - item.src_pos.y).abs() < 10.0 {
                mid_y += 35.0;
            }
            (
                stub_src,
                item.src_pos.y.min(item.tgt_pos.y).min(mid_y),
                item.src_pos.y.max(item.tgt_pos.y).max(mid_y),
            )
        };
        conn_data.push(RoutedConn {
            conn: item.conn,
            src_pos: item.src_pos,
            tgt_pos: item.tgt_pos,
            manual_nudge: item.manual_nudge,
            ideal_x,
            y_min,
            y_max,
            src_y: item.src_pos.y,
            tgt_y: item.tgt_pos.y,
        });
    }

    let obs_bucket_w = 120.0_f32;
    let mut obs_buckets: std::collections::HashMap<i32, Vec<usize>> =
        std::collections::HashMap::with_capacity(obstacles.len());
    for (oi, obs) in obstacles.iter().enumerate() {
        let c0 = (obs.x1 / obs_bucket_w).floor() as i32;
        let c1 = (obs.x2 / obs_bucket_w).floor() as i32;
        for col in c0..=c1 {
            obs_buckets.entry(col).or_default().push(oi);
        }
    }

    conn_data.sort_by(|a, b| {
        a.ideal_x
            .partial_cmp(&b.ideal_x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                a.src_y
                    .partial_cmp(&b.src_y)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });

    let mut corridors: Vec<Vec<RoutedConn>> = Vec::new();
    for item in conn_data {
        if let Some(last_corridor) = corridors.last_mut() {
            let avg_x =
                last_corridor.iter().map(|c| c.ideal_x).sum::<f32>() / last_corridor.len() as f32;
            if (item.ideal_x - avg_x).abs() <= 34.0 {
                last_corridor.push(item);
                continue;
            }
        }
        corridors.push(vec![item]);
    }

    let mut offsets = std::collections::HashMap::with_capacity(inputs.len());
    let mut detours = std::collections::HashMap::new();
    // Global occupied forward vertical trunk tracks: (mid_x, y_min, y_max, net_key)
    let mut occupied_tracks: Vec<(f32, f32, f32, (usize, usize))> =
        Vec::with_capacity(inputs.len());
    let lane_spacing = 9.0_f32;

    for mut corridor in corridors {
        corridor.sort_by(|a, b| {
            a.y_min
                .partial_cmp(&b.y_min)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    a.y_max
                        .partial_cmp(&b.y_max)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });

        let mut y_clusters: Vec<Vec<RoutedConn>> = Vec::new();
        let mut current_cluster: Vec<RoutedConn> = Vec::new();
        let mut cluster_max_y = f32::MIN;

        for item in corridor {
            if current_cluster.is_empty() {
                cluster_max_y = item.y_max;
                current_cluster.push(item);
            } else if item.y_min <= cluster_max_y + 4.0 {
                cluster_max_y = cluster_max_y.max(item.y_max);
                current_cluster.push(item);
            } else {
                y_clusters.push(current_cluster);
                cluster_max_y = item.y_max;
                current_cluster = vec![item];
            }
        }
        if !current_cluster.is_empty() {
            y_clusters.push(current_cluster);
        }

        for cluster in y_clusters {
            struct NetGroup {
                net_key: (usize, usize),
                conns: Vec<RoutedConn>,
                avg_src_y: f32,
                avg_tgt_y: f32,
            }

            let mut net_map: std::collections::HashMap<(usize, usize), Vec<RoutedConn>> =
                std::collections::HashMap::new();
            for item in cluster {
                net_map
                    .entry((item.conn.src_comp_id, item.conn.src_port))
                    .or_default()
                    .push(item);
            }

            let mut nets: Vec<NetGroup> = net_map
                .into_iter()
                .map(|(net_key, conns)| {
                    let n = conns.len() as f32;
                    let avg_src_y = conns.iter().map(|c| c.src_y).sum::<f32>() / n;
                    let avg_tgt_y = conns.iter().map(|c| c.tgt_y).sum::<f32>() / n;
                    NetGroup {
                        net_key,
                        conns,
                        avg_src_y,
                        avg_tgt_y,
                    }
                })
                .collect();

            nets.sort_by(|a, b| {
                let a_down = a.avg_tgt_y >= a.avg_src_y;
                let b_down = b.avg_tgt_y >= b.avg_src_y;

                match (a_down, b_down) {
                    (true, true) => b
                        .avg_src_y
                        .partial_cmp(&a.avg_src_y)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(
                            b.avg_tgt_y
                                .partial_cmp(&a.avg_tgt_y)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                        .then(a.net_key.cmp(&b.net_key)),
                    (false, false) => a
                        .avg_src_y
                        .partial_cmp(&b.avg_src_y)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(
                            a.avg_tgt_y
                                .partial_cmp(&b.avg_tgt_y)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                        .then(a.net_key.cmp(&b.net_key)),
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                }
            });

            let num_lanes = nets.len();
            let center_lane = (num_lanes.saturating_sub(1)) as f32 / 2.0;

            for (lane_idx, net) in nets.into_iter().enumerate() {
                let mut pixel_offset = if num_lanes <= 1 {
                    0.0
                } else {
                    (lane_idx as f32 - center_lane) * lane_spacing
                };

                // Check post-clamp X track occupancy across unrelated nets whose Y spans intersect
                if let Some(rep) = net.conns.first()
                    && rep.tgt_pos.x >= rep.src_pos.x + 20.0
                {
                    let net_y_min = net.conns.iter().map(|c| c.y_min).fold(f32::MAX, f32::min);
                    let net_y_max = net.conns.iter().map(|c| c.y_max).fold(f32::MIN, f32::max);
                    let span = rep.tgt_pos.x - rep.src_pos.x;
                    let margin = 12.0_f32.min(span * 0.42);
                    let min_x = rep.src_pos.x + margin;
                    let max_x = rep.tgt_pos.x - margin;

                    let conflicts = |cand_x: f32| -> bool {
                        occupied_tracks.iter().any(|&(tx, ty0, ty1, tkey)| {
                            tkey != net.net_key
                                && (tx - cand_x).abs() < 6.5
                                && net_y_min <= ty1 + 2.0
                                && net_y_max >= ty0 - 2.0
                        })
                    };

                    let base_cand =
                        (rep.ideal_x + pixel_offset + rep.manual_nudge).clamp(min_x, max_x);
                    let mut chosen_x = base_cand;
                    if conflicts(base_cand) {
                        for step in 1..=10 {
                            let d = (step as f32) * lane_spacing;
                            let cand_pos = (rep.ideal_x + pixel_offset + d + rep.manual_nudge)
                                .clamp(min_x, max_x);
                            if (cand_pos - base_cand).abs() > 2.0 && !conflicts(cand_pos) {
                                pixel_offset += d;
                                chosen_x = cand_pos;
                                break;
                            }
                            let cand_neg = (rep.ideal_x + pixel_offset - d + rep.manual_nudge)
                                .clamp(min_x, max_x);
                            if (cand_neg - base_cand).abs() > 2.0 && !conflicts(cand_neg) {
                                pixel_offset -= d;
                                chosen_x = cand_neg;
                                break;
                            }
                        }
                    }
                    occupied_tracks.push((chosen_x, net_y_min, net_y_max, net.net_key));
                }

                for item in net.conns {
                    offsets.insert(item.conn, pixel_offset);
                    let total_offset = pixel_offset + item.manual_nudge;

                    if item.tgt_pos.x >= item.src_pos.x + 20.0 {
                        let margin = 10.0_f32.min((item.tgt_pos.x - item.src_pos.x) * 0.45);
                        let mid_x = (item.src_pos.x
                            + (item.tgt_pos.x - item.src_pos.x) * 0.5
                            + total_offset)
                            .clamp(item.src_pos.x + margin, item.tgt_pos.x - margin);

                        let min_col =
                            ((item.src_pos.x.min(mid_x) - 20.0) / obs_bucket_w).floor() as i32;
                        let max_col =
                            ((item.tgt_pos.x.max(mid_x) + 20.0) / obs_bucket_w).floor() as i32;
                        let mut local_obs_indices = Vec::new();
                        for col in min_col..=max_col {
                            if let Some(bucket) = obs_buckets.get(&col) {
                                for &oi in bucket {
                                    if !local_obs_indices.contains(&oi) {
                                        local_obs_indices.push(oi);
                                    }
                                }
                            }
                        }

                        let mut block_top = f32::INFINITY;
                        let mut block_bottom = f32::NEG_INFINITY;
                        let mut hit_obstacle = false;

                        for &oi in &local_obs_indices {
                            let obs = &obstacles[oi];
                            if obs.id == item.conn.src_comp_id || obs.id == item.conn.tgt_comp_id {
                                continue;
                            }
                            let seg1_hits = item.src_pos.y > obs.y1
                                && item.src_pos.y < obs.y2
                                && mid_x > obs.x1
                                && item.src_pos.x < obs.x2;
                            let seg2_hits = mid_x > obs.x1
                                && mid_x < obs.x2
                                && item.y_max > obs.y1
                                && item.y_min < obs.y2;
                            let seg3_hits = item.tgt_pos.y > obs.y1
                                && item.tgt_pos.y < obs.y2
                                && item.tgt_pos.x > obs.x1
                                && mid_x < obs.x2;

                            if seg1_hits || seg2_hits || seg3_hits {
                                hit_obstacle = true;
                                block_top = block_top.min(obs.y1);
                                block_bottom = block_bottom.max(obs.y2);
                            }
                        }

                        if hit_obstacle {
                            let x_span_min = item.src_pos.x + 12.0;
                            let x_span_max = item.tgt_pos.x - 12.0;
                            let lane_pad = (lane_idx as f32) * 8.0;

                            let mut cand_top = block_top - 10.0 - lane_pad;
                            let mut cand_bot = block_bottom + 10.0 + lane_pad;

                            for _pass in 0..4 {
                                for &oi in &local_obs_indices {
                                    let obs = &obstacles[oi];
                                    if obs.id == item.conn.src_comp_id
                                        || obs.id == item.conn.tgt_comp_id
                                    {
                                        continue;
                                    }
                                    if obs.x2 > x_span_min && obs.x1 < x_span_max {
                                        if cand_top > obs.y1 && cand_top < obs.y2 {
                                            cand_top = obs.y1 - 10.0 - lane_pad;
                                        }
                                        if cand_bot > obs.y1 && cand_bot < obs.y2 {
                                            cand_bot = obs.y2 + 10.0 + lane_pad;
                                        }
                                    }
                                }
                            }

                            let cost_top = (item.src_pos.y - cand_top).abs()
                                + (item.tgt_pos.y - cand_top).abs();
                            let cost_bot = (item.src_pos.y - cand_bot).abs()
                                + (item.tgt_pos.y - cand_bot).abs();
                            let detour_y = if cost_top <= cost_bot {
                                cand_top
                            } else {
                                cand_bot
                            };
                            detours.insert(item.conn, detour_y);
                        }
                    } else {
                        // Backward/loopback obstacle avoidance for intermediate obstacles along bridge Y
                        let offset_x = total_offset.abs() * 0.7;
                        let target_stagger = item.conn.tgt_port as f32 * 6.0;
                        let stub_src = item.src_pos.x + 22.0 + offset_x;
                        let stub_tgt = item.tgt_pos.x - 22.0 - offset_x - target_stagger;
                        let mut mid_y =
                            item.src_pos.y + (item.tgt_pos.y - item.src_pos.y) * 0.5 + total_offset;
                        if (item.tgt_pos.y - item.src_pos.y).abs() < 10.0 {
                            mid_y += 35.0;
                        }
                        let bx_min = stub_src.min(stub_tgt);
                        let bx_max = stub_src.max(stub_tgt);
                        let min_col = ((bx_min - 20.0) / obs_bucket_w).floor() as i32;
                        let max_col = ((bx_max + 20.0) / obs_bucket_w).floor() as i32;
                        let mut local_obs_indices = Vec::new();
                        for col in min_col..=max_col {
                            if let Some(bucket) = obs_buckets.get(&col) {
                                for &oi in bucket {
                                    if !local_obs_indices.contains(&oi) {
                                        local_obs_indices.push(oi);
                                    }
                                }
                            }
                        }

                        let mut block_top = f32::INFINITY;
                        let mut block_bottom = f32::NEG_INFINITY;
                        let mut hit = false;
                        for &oi in &local_obs_indices {
                            let obs = &obstacles[oi];
                            if obs.id == item.conn.src_comp_id || obs.id == item.conn.tgt_comp_id {
                                continue;
                            }
                            if bx_max > obs.x1
                                && bx_min < obs.x2
                                && mid_y > obs.y1
                                && mid_y < obs.y2
                            {
                                hit = true;
                                block_top = block_top.min(obs.y1);
                                block_bottom = block_bottom.max(obs.y2);
                            }
                        }
                        if hit {
                            let lane_pad = (lane_idx as f32) * 8.0;
                            let mut cand_top = block_top - 12.0 - lane_pad;
                            let mut cand_bot = block_bottom + 12.0 + lane_pad;
                            for _pass in 0..4 {
                                for &oi in &local_obs_indices {
                                    let obs = &obstacles[oi];
                                    if obs.id == item.conn.src_comp_id
                                        || obs.id == item.conn.tgt_comp_id
                                    {
                                        continue;
                                    }
                                    if bx_max > obs.x1 && bx_min < obs.x2 {
                                        if cand_top > obs.y1 && cand_top < obs.y2 {
                                            cand_top = obs.y1 - 12.0 - lane_pad;
                                        }
                                        if cand_bot > obs.y1 && cand_bot < obs.y2 {
                                            cand_bot = obs.y2 + 12.0 + lane_pad;
                                        }
                                    }
                                }
                            }
                            let cost_top = (item.src_pos.y - cand_top).abs()
                                + (item.tgt_pos.y - cand_top).abs();
                            let cost_bot = (item.src_pos.y - cand_bot).abs()
                                + (item.tgt_pos.y - cand_bot).abs();
                            detours.insert(
                                item.conn,
                                if cost_top <= cost_bot {
                                    cand_top
                                } else {
                                    cand_bot
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    RouteOutput { offsets, detours }
}

impl Editor {
    pub fn get_connection_style(&self, conn: &VisualConnection) -> (Color, f32) {
        let wire_state = self.get_raw_wire_state(conn.src_comp_id, conn.src_port);

        let base_color = theme::signal_color_for_state(wire_state).mq();
        let thickness = match wire_state {
            0b00 => 1.3 * self.canvas.zoom,
            0b01 => 1.6 * self.canvas.zoom,
            0b10 => 2.2 * self.canvas.zoom,
            _ => 2.8 * self.canvas.zoom,
        };
        let color = self
            .circuit
            .color_overrides
            .get_wire_color(conn)
            .unwrap_or(base_color);
        (color, thickness)
    }

    pub fn get_connection_routing_offset(&self, conn: &VisualConnection) -> f32 {
        let base_offset = self.circuit.wire_offsets.get(conn).copied().unwrap_or(0.0);
        let manual_nudge = self.circuit.wire_nudges.get(conn).copied().unwrap_or(0.0);
        base_offset + manual_nudge
    }

    pub fn get_connection_detour_y(&self, conn: &VisualConnection) -> Option<f32> {
        self.circuit.wire_detours.get(conn).copied()
    }

    pub fn recompute_wire_offsets(
        &mut self,
        affected_comps: Option<&std::collections::HashSet<usize>>,
    ) {
        let is_incremental = affected_comps.is_some_and(|s| !s.is_empty())
            && self.circuit.wire_offsets.len() == self.circuit.connections.len();

        let pad = 8.0_f32;
        let obstacles: Vec<RouteObstacle> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type != ComponentType::Junction)
            .map(|c| RouteObstacle {
                id: c.id,
                x1: c.pos.x - pad,
                y1: c.pos.y - pad,
                x2: c.pos.x + c.width + pad,
                y2: c.pos.y + c.height + pad,
            })
            .collect();

        let mut inputs = Vec::with_capacity(if is_incremental {
            16
        } else {
            self.circuit.connections.len()
        });
        for conn in &self.circuit.connections {
            if let Some(affected) = affected_comps
                && is_incremental
                && !affected.contains(&conn.src_comp_id)
                && !affected.contains(&conn.tgt_comp_id)
            {
                continue;
            }
            if let (Some(src), Some(tgt)) = (
                self.get_component(conn.src_comp_id),
                self.get_component(conn.tgt_comp_id),
            ) {
                let (src_pos, tgt_pos) = self.get_connection_ports(conn, src, tgt);
                let manual_nudge = self.circuit.wire_nudges.get(conn).copied().unwrap_or(0.0);
                inputs.push(RouteInputWire {
                    conn: *conn,
                    src_pos,
                    tgt_pos,
                    manual_nudge,
                });
            }
        }

        let routed = compute_routed_wires_pure(&inputs, &obstacles);

        if is_incremental {
            for (k, v) in routed.offsets {
                self.circuit.wire_offsets.insert(k, v);
            }
            if let Some(affected) = affected_comps {
                self.circuit.wire_detours.retain(|c, _| {
                    !affected.contains(&c.src_comp_id) && !affected.contains(&c.tgt_comp_id)
                });
            }
            for (k, v) in routed.detours {
                self.circuit.wire_detours.insert(k, v);
            }
        } else {
            self.circuit.wire_offsets = routed.offsets;
            self.circuit.wire_detours = routed.detours;
        }
        self.circuit.wire_lane_grid.clear();
        self.canvas.last_wire_recompute_was_incremental = is_incremental;
        self.canvas.bump_topology_epoch();
    }

    pub fn get_blueprint_connection_routing_offset(
        &self,
        conn: &crate::engine::Connection,
        blueprint: &crate::engine::ChipBlueprint,
    ) -> f32 {
        let mut sharing: Vec<&crate::engine::Connection> = blueprint
            .connections
            .iter()
            .filter(|c| c.source == conn.source)
            .collect();

        let fanout_offset = if sharing.len() <= 1 {
            0.0
        } else {
            sharing.sort_by(|a, b| {
                use crate::engine::TargetPort;
                let (type_a, idx_a, port_a) = match a.target {
                    TargetPort::ChipOutput(i) => (1, i, 0),
                    TargetPort::ComponentInput {
                        component_idx,
                        port_idx,
                    } => (0, component_idx, port_idx),
                };
                let (type_b, idx_b, port_b) = match b.target {
                    TargetPort::ChipOutput(i) => (1, i, 0),
                    TargetPort::ComponentInput {
                        component_idx,
                        port_idx,
                    } => (0, component_idx, port_idx),
                };

                type_a
                    .cmp(&type_b)
                    .then(idx_a.cmp(&idx_b))
                    .then(port_a.cmp(&port_b))
            });

            if let Some(idx) = sharing.iter().position(|c| c.target == conn.target) {
                let n = sharing.len() as f32;
                (idx as f32 - (n - 1.0) / 2.0) * 8.0
            } else {
                0.0
            }
        };

        use crate::engine::TargetPort;
        let (tgt_comp_id, tgt_port) = match conn.target {
            TargetPort::ChipOutput(i) => (8888, i),
            TargetPort::ComponentInput {
                component_idx,
                port_idx,
            } => (component_idx, port_idx),
        };
        let hash = (tgt_comp_id + tgt_port) % 3;
        let hash_offset = (hash as f32 - 1.0) * 4.0;

        fanout_offset + hash_offset
    }

    /// Compute all orthogonal Manhattan wire segments for a given connection, in screen space,
    /// optionally using a horizontal detour channel (`detour_y_screen`) to bypass intermediate components.
    pub fn compute_wire_segments_screen_with_detour(
        src_pos: Vec2,
        tgt_pos: Vec2,
        routing_offset: f32,
        detour_y_screen: Option<f32>,
        tgt_port: usize,
        zoom: f32,
    ) -> Vec<(Vec2, Vec2)> {
        if let Some(detour_y) = detour_y_screen {
            if tgt_pos.x >= src_pos.x + 20.0 * zoom {
                let span_x = tgt_pos.x - src_pos.x;
                let stub = (18.0 * zoom + routing_offset.abs() * 0.6 * zoom).min(span_x * 0.35);
                let x1 = src_pos.x + stub;
                let x2 = tgt_pos.x - stub;

                return vec![
                    (Vec2::new(src_pos.x, src_pos.y), Vec2::new(x1, src_pos.y)),
                    (Vec2::new(x1, src_pos.y), Vec2::new(x1, detour_y)),
                    (Vec2::new(x1, detour_y), Vec2::new(x2, detour_y)),
                    (Vec2::new(x2, detour_y), Vec2::new(x2, tgt_pos.y)),
                    (Vec2::new(x2, tgt_pos.y), Vec2::new(tgt_pos.x, tgt_pos.y)),
                ];
            } else {
                let offset_x = routing_offset.abs() * 0.7 * zoom;
                let target_stagger = (tgt_port as f32 * 6.0) * zoom;
                let stub_src = src_pos.x + 22.0 * zoom + offset_x;
                let stub_tgt = tgt_pos.x - 22.0 * zoom - offset_x - target_stagger;
                return vec![
                    (
                        Vec2::new(src_pos.x, src_pos.y),
                        Vec2::new(stub_src, src_pos.y),
                    ),
                    (
                        Vec2::new(stub_src, src_pos.y),
                        Vec2::new(stub_src, detour_y),
                    ),
                    (Vec2::new(stub_src, detour_y), Vec2::new(stub_tgt, detour_y)),
                    (
                        Vec2::new(stub_tgt, detour_y),
                        Vec2::new(stub_tgt, tgt_pos.y),
                    ),
                    (
                        Vec2::new(stub_tgt, tgt_pos.y),
                        Vec2::new(tgt_pos.x, tgt_pos.y),
                    ),
                ];
            }
        }
        Self::compute_wire_segments_screen(src_pos, tgt_pos, routing_offset, tgt_port, zoom)
    }

    /// Compute all orthogonal Manhattan wire segments for a given connection, in screen space.
    pub fn compute_wire_segments_screen(
        src_pos: Vec2,
        tgt_pos: Vec2,
        routing_offset: f32,
        tgt_port: usize,
        zoom: f32,
    ) -> Vec<(Vec2, Vec2)> {
        let mut segments = Vec::with_capacity(5);
        if tgt_pos.x >= src_pos.x + 20.0 * zoom {
            let offset = routing_offset * zoom;
            let mut mid_x = src_pos.x + (tgt_pos.x - src_pos.x) / 2.0 + offset;
            let margin = (10.0 * zoom).min((tgt_pos.x - src_pos.x) * 0.45);
            mid_x = mid_x.clamp(src_pos.x + margin, tgt_pos.x - margin);

            segments.push((Vec2::new(src_pos.x, src_pos.y), Vec2::new(mid_x, src_pos.y)));
            if (tgt_pos.y - src_pos.y).abs() > 0.5 {
                segments.push((Vec2::new(mid_x, src_pos.y), Vec2::new(mid_x, tgt_pos.y)));
            }
            segments.push((Vec2::new(mid_x, tgt_pos.y), Vec2::new(tgt_pos.x, tgt_pos.y)));
        } else {
            let offset_x = routing_offset.abs() * 0.7 * zoom;
            let offset_y = routing_offset * zoom;
            let target_stagger = (tgt_port as f32 * 6.0) * zoom;

            let stub_src = src_pos.x + 20.0 * zoom + offset_x;
            let stub_tgt = tgt_pos.x - 20.0 * zoom - offset_x - target_stagger;

            let mut mid_y = src_pos.y + (tgt_pos.y - src_pos.y) / 2.0 + offset_y;
            if (tgt_pos.y - src_pos.y).abs() < 10.0 * zoom {
                mid_y += 35.0 * zoom;
            }

            segments.push((
                Vec2::new(src_pos.x, src_pos.y),
                Vec2::new(stub_src, src_pos.y),
            ));
            segments.push((Vec2::new(stub_src, src_pos.y), Vec2::new(stub_src, mid_y)));
            segments.push((Vec2::new(stub_src, mid_y), Vec2::new(stub_tgt, mid_y)));
            segments.push((Vec2::new(stub_tgt, mid_y), Vec2::new(stub_tgt, tgt_pos.y)));
            segments.push((
                Vec2::new(stub_tgt, tgt_pos.y),
                Vec2::new(tgt_pos.x, tgt_pos.y),
            ));
        }
        segments
    }

    /// Compute all Manhattan wire segments in world space (without zoom).
    pub fn compute_wire_segments_world(
        src_pos: Vec2,
        tgt_pos: Vec2,
        routing_offset: f32,
        tgt_port: usize,
    ) -> Vec<(Vec2, Vec2)> {
        Self::compute_wire_segments_screen(src_pos, tgt_pos, routing_offset, tgt_port, 1.0)
    }

    /// Find all wire intersections (T-junctions and orthogonal crossings) across visible connections (screen space).
    pub fn find_wire_intersections(
        &self,
        visible_wires: &[&VisualConnection],
    ) -> Vec<WireIntersection> {
        let sw = self.screen_width();
        let sh = self.screen_height();
        let screen_rect = Rect::new(-20.0, -20.0, sw + 40.0, sh + 40.0);
        self.find_wire_intersections_in_space(visible_wires, screen_rect, false)
    }

    /// Find all wire intersections in invariant world coordinates (pan/zoom/state independent) for caching.
    pub fn find_wire_intersections_world(
        &self,
        visible_wires: &[&VisualConnection],
        world_bounds: Rect,
    ) -> Vec<WireIntersection> {
        self.find_wire_intersections_in_space(visible_wires, world_bounds, true)
    }

    fn find_wire_intersections_in_space(
        &self,
        visible_wires: &[&VisualConnection],
        cull_rect: Rect,
        world_space: bool,
    ) -> Vec<WireIntersection> {
        let mut all_segments = Vec::new();
        let mut seg_id_counter = 0;
        let eval_zoom = if world_space { 1.0 } else { self.canvas.zoom };

        for (conn_idx, &wire) in visible_wires.iter().enumerate() {
            let src_comp = self.get_component(wire.src_comp_id);
            let tgt_comp = self.get_component(wire.tgt_comp_id);

            if let (Some(src), Some(tgt)) = (src_comp, tgt_comp) {
                let (src_p, tgt_p) = self.get_connection_ports(wire, src, tgt);
                let src_pos = if world_space {
                    src_p
                } else {
                    self.to_screen_space(src_p)
                };
                let tgt_pos = if world_space {
                    tgt_p
                } else {
                    self.to_screen_space(tgt_p)
                };

                let offset = self.get_connection_routing_offset(wire);
                let detour_y = self.get_connection_detour_y(wire).map(|dy| {
                    if world_space {
                        dy
                    } else {
                        self.to_screen_space(Vec2::new(0.0, dy)).y
                    }
                });
                let segments = Self::compute_wire_segments_screen_with_detour(
                    src_pos,
                    tgt_pos,
                    offset,
                    detour_y,
                    wire.tgt_port,
                    eval_zoom,
                );

                for (a, b) in segments {
                    if a.distance(b) < 1.0 {
                        continue;
                    }
                    let min_x = a.x.min(b.x);
                    let max_x = a.x.max(b.x);
                    let min_y = a.y.min(b.y);
                    let max_y = a.y.max(b.y);

                    // Frustum Culling
                    if min_x > cull_rect.right()
                        || max_x < cull_rect.left()
                        || min_y > cull_rect.bottom()
                        || max_y < cull_rect.top()
                    {
                        continue;
                    }

                    all_segments.push(IdentifiedSegment {
                        a,
                        b,
                        conn_idx,
                        seg_id: seg_id_counter,
                    });
                    seg_id_counter += 1;
                }
            }
        }

        // Spatial Grid for O(N) intersection search
        let cell_size = (50.0 * eval_zoom).max(4.0);
        let mut grid: std::collections::HashMap<(i32, i32), Vec<IdentifiedSegment>> =
            std::collections::HashMap::new();

        for seg in &all_segments {
            let min_x = seg.a.x.min(seg.b.x);
            let max_x = seg.a.x.max(seg.b.x);
            let min_y = seg.a.y.min(seg.b.y);
            let max_y = seg.a.y.max(seg.b.y);

            let start_col = (min_x / cell_size).floor() as i32;
            let end_col = (max_x / cell_size).floor() as i32;
            let start_row = (min_y / cell_size).floor() as i32;
            let end_row = (max_y / cell_size).floor() as i32;

            for col in start_col..=end_col {
                for row in start_row..=end_row {
                    grid.entry((col, row)).or_default().push(seg.clone());
                }
            }
        }

        let mut intersections = Vec::new();
        let mut seen_crossings: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::new();
        let mut seen_junctions: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::new();
        let mut checked_pairs: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();

        let bucket_eps = (3.0 * eval_zoom).max(1.0);
        let crossing_margin = (5.0 * eval_zoom).max(2.0);
        let junction_tol = (2.0 * eval_zoom).max(0.75);

        for cell in grid.values() {
            for i in 0..cell.len() {
                let s1 = &cell[i];
                for s2 in &cell[(i + 1)..] {
                    if s1.conn_idx == s2.conn_idx {
                        continue;
                    }

                    let pair = if s1.seg_id < s2.seg_id {
                        (s1.seg_id, s2.seg_id)
                    } else {
                        (s2.seg_id, s1.seg_id)
                    };
                    if !checked_pairs.insert(pair) {
                        continue;
                    }

                    let seg_i_horizontal = is_horizontal(s1.a, s1.b);
                    let seg_j_horizontal = is_horizontal(s2.a, s2.b);

                    // Only perpendicular (one horizontal, one vertical) segments can form a crossing or T-junction
                    if seg_i_horizontal == seg_j_horizontal {
                        continue;
                    }

                    let (h_seg, v_seg) = if seg_i_horizontal { (s1, s2) } else { (s2, s1) };

                    let h_min_x = h_seg.a.x.min(h_seg.b.x);
                    let h_max_x = h_seg.a.x.max(h_seg.b.x);
                    let h_y = (h_seg.a.y + h_seg.b.y) * 0.5;

                    let v_min_y = v_seg.a.y.min(v_seg.b.y);
                    let v_max_y = v_seg.a.y.max(v_seg.b.y);
                    let v_x = (v_seg.a.x + v_seg.b.x) * 0.5;

                    let point = Vec2::new(v_x, h_y);

                    let conn_i = visible_wires[s1.conn_idx];
                    let conn_j = visible_wires[s2.conn_idx];

                    if wires_share_endpoint(conn_i, conn_j) {
                        let x_on_h = v_x >= h_min_x - junction_tol && v_x <= h_max_x + junction_tol;
                        let y_on_v = h_y >= v_min_y - junction_tol && h_y <= v_max_y + junction_tol;
                        let x_strictly_inside_h =
                            v_x > h_min_x + crossing_margin && v_x < h_max_x - crossing_margin;
                        let y_strictly_inside_v =
                            h_y > v_min_y + crossing_margin && h_y < v_max_y - crossing_margin;

                        if x_on_h && y_on_v && (x_strictly_inside_h || y_strictly_inside_v) {
                            let bx = (point.x / bucket_eps).round() as i32;
                            let by = (point.y / bucket_eps).round() as i32;
                            if seen_junctions.insert((bx, by)) {
                                let (color, thickness) = self.get_connection_style(conn_i);
                                intersections.push(WireIntersection {
                                    point,
                                    junction_type: JunctionType::Connected,
                                    primary_conn: *conn_i,
                                    lower_conn: None,
                                    upper_horizontal: true,
                                    upper_conn: None,
                                    lower_color: color,
                                    lower_thickness: thickness,
                                    upper_color: color,
                                    upper_thickness: thickness,
                                });
                            }
                        }
                        continue;
                    }

                    // Strict interior orthogonal crossing between two unrelated electrical nets
                    if v_x > h_min_x + crossing_margin
                        && v_x < h_max_x - crossing_margin
                        && h_y > v_min_y + crossing_margin
                        && h_y < v_max_y - crossing_margin
                    {
                        let bx = (point.x / bucket_eps).round() as i32;
                        let by = (point.y / bucket_eps).round() as i32;
                        let mut already_seen = false;
                        for dx in -1..=1 {
                            for dy in -1..=1 {
                                if seen_crossings.contains(&(bx + dx, by + dy)) {
                                    already_seen = true;
                                    break;
                                }
                            }
                        }
                        if already_seen {
                            continue;
                        }
                        seen_crossings.insert((bx, by));

                        // The horizontal wire always bridges over the vertical wire
                        let lower_conn = visible_wires[v_seg.conn_idx];
                        let (lower_color, lower_thickness) = self.get_connection_style(lower_conn);

                        let upper_conn = visible_wires[h_seg.conn_idx];
                        let (upper_color, upper_thickness) = self.get_connection_style(upper_conn);

                        intersections.push(WireIntersection {
                            point,
                            junction_type: JunctionType::Crossing,
                            primary_conn: *upper_conn,
                            lower_conn: Some(*lower_conn),
                            upper_horizontal: true,
                            upper_conn: Some(*upper_conn),
                            lower_color,
                            lower_thickness,
                            upper_color,
                            upper_thickness,
                        });
                    }
                }
            }
        }

        intersections
    }

    pub fn draw_wire_junctions(&self, painter: &egui::Painter, intersections: &[WireIntersection]) {
        for int in intersections {
            if int.junction_type == JunctionType::Connected {
                let radius = (int.upper_thickness * 1.45).max(3.2 * self.canvas.zoom);
                draw_circle_filled(painter, int.point.x, int.point.y, radius, int.upper_color);
            }
        }
    }

    /// Draws cached world-space T-junction solder dots with live 4-state signal colors.
    pub fn draw_wire_junctions_world(
        &self,
        painter: &egui::Painter,
        intersections: &[WireIntersection],
    ) {
        for int in intersections {
            if int.junction_type == JunctionType::Connected {
                let (color, thickness) = self.get_connection_style(&int.primary_conn);
                let screen_pt = self.to_screen_space(int.point);
                let radius = (thickness * 1.45).max(3.2 * self.canvas.zoom);
                draw_circle_filled(painter, screen_pt.x, screen_pt.y, radius, color);
            }
        }
    }
}

fn is_horizontal(a: Vec2, b: Vec2) -> bool {
    (a.y - b.y).abs() < (a.x - b.x).abs()
}

fn wires_share_endpoint(a: &VisualConnection, b: &VisualConnection) -> bool {
    (a.src_comp_id == b.src_comp_id && a.src_port == b.src_port)
        || (a.tgt_comp_id == b.tgt_comp_id && a.tgt_port == b.tgt_port)
        || (a.src_comp_id == b.tgt_comp_id && a.src_port == b.tgt_port)
        || (a.tgt_comp_id == b.src_comp_id && a.tgt_port == b.src_port)
}

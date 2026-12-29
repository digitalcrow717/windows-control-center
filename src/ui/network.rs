use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use eframe::egui::{self, Ui};
use egui_extras::{Column, TableBuilder};
use netstat2::{AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, get_sockets_info};

use crate::monitor::Snapshot;
use crate::util;

struct Connection {
    proto: &'static str,
    local: String,
    remote: String,
    state: String,
    pid: Option<u32>,
}

fn connections() -> Result<Vec<Connection>, String> {
    let sockets = get_sockets_info(
        AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
        ProtocolFlags::TCP | ProtocolFlags::UDP,
    )
    .map_err(|e| e.to_string())?;
    Ok(sockets
        .into_iter()
        .map(|socket| {
            let pid = socket.associated_pids.first().copied();
            match socket.protocol_socket_info {
                ProtocolSocketInfo::Tcp(t) => Connection {
                    proto: "TCP",
                    local: SocketAddr::new(t.local_addr, t.local_port).to_string(),
                    remote: if t.remote_port == 0 {
                        String::new()
                    } else {
                        SocketAddr::new(t.remote_addr, t.remote_port).to_string()
                    },
                    state: t.state.to_string(),
                    pid,
                },
                ProtocolSocketInfo::Udp(u) => Connection {
                    proto: "UDP",
                    local: SocketAddr::new(u.local_addr, u.local_port).to_string(),
                    remote: String::new(),
                    state: String::new(),
                    pid,
                },
            }
        })
        .collect())
}

#[derive(Default)]
pub struct View {
    filter: String,
    list: Vec<Connection>,
    error: Option<String>,
    updated: Option<Instant>,
}

impl View {
    pub fn show(&mut self, ui: &mut Ui, s: &Snapshot) {
        if self.updated.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            match connections() {
                Ok(mut list) => {
                    list.sort_by(|a, b| (&a.state, a.pid).cmp(&(&b.state, b.pid)));
                    self.list = list;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
            self.updated = Some(Instant::now());
        }

        ui.heading("Сеть");
        egui::ScrollArea::vertical().id_salt("adapters").max_height(150.0).show(ui, |ui| {
            egui::Grid::new("nets").striped(true).show(ui, |ui| {
                for h in ["Адаптер", "↓/с", "↑/с", "Получено", "Отправлено", "IP"] {
                    ui.strong(h);
                }
                ui.end_row();
                for n in &s.nets {
                    ui.label(&n.name);
                    ui.label(util::bytes(n.rx_per_sec as u64));
                    ui.label(util::bytes(n.tx_per_sec as u64));
                    ui.label(util::bytes(n.rx_total));
                    ui.label(util::bytes(n.tx_total));
                    ui.label(&n.ips);
                    ui.end_row();
                }
            });
        });
        ui.separator();

        let names: HashMap<u32, &str> = s.procs.iter().map(|p| (p.pid, p.name.as_str())).collect();
        let name_of = |pid: Option<u32>| match pid {
            Some(p) => format!("{} ({p})", names.get(&p).copied().unwrap_or("?")),
            None => "?".into(),
        };
        let needle = self.filter.to_lowercase();
        let rows: Vec<(&Connection, String)> = self
            .list
            .iter()
            .map(|c| (c, name_of(c.pid)))
            .filter(|(c, name)| {
                needle.is_empty()
                    || [name.as_str(), c.proto, &c.local, &c.remote, &c.state]
                        .iter()
                        .any(|f| f.to_lowercase().contains(&needle))
            })
            .collect();

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Процесс, адрес, порт, ESTABLISHED…"),
            );
            ui.label(format!("Соединений и портов: {}", rows.len()));
        });
        if let Some(e) = &self.error {
            ui.colored_label(super::widgets::RED, e);
        }

        TableBuilder::new(ui)
            .striped(true)
            .column(Column::exact(45.0))
            .column(Column::initial(230.0).clip(true).resizable(true))
            .column(Column::initial(230.0).clip(true).resizable(true))
            .column(Column::exact(110.0))
            .column(Column::remainder().clip(true))
            .header(22.0, |mut header| {
                for h in ["Тип", "Локальный", "Удалённый", "Состояние", "Процесс"] {
                    header.col(|ui| {
                        ui.strong(h);
                    });
                }
            })
            .body(|body| {
                body.rows(18.0, rows.len(), |mut row| {
                    let (c, name) = &rows[row.index()];
                    for text in [c.proto, &c.local, &c.remote, &c.state, name] {
                        row.col(|ui| {
                            ui.label(text);
                        });
                    }
                });
            });
        ui.ctx().request_repaint_after(Duration::from_secs(2));
    }
}

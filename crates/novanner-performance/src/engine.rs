//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Motor de tweaks basado en Bear Performance, de Bear Client y Saayk
//! (MIT); ver `LICENSE-BEAR`. Diferencia clave con Bear: el historial se
//! guarda en SQLite ANTES de escribir ningún valor (estado `pending` con
//! el valor anterior exacto o «no existía»), luego se aplica, se relee y
//! se verifica (`confirmed`). Al restaurar también se verifica releyendo.
//! Si algo falla a mitad, la fila queda `failed` y visible para reintentar
//! o restaurar; nunca se finge que quedó aplicado.

use crate::catalog::{self, Tweak};
use crate::native;
use crate::store::Db;
use crate::sys::{self, number_of, power, reg, Res, PLAN_HIGH, PLAN_ULTIMATE};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const SERVICES: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\";
const INTERFACES: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces";
const NET_CLASS: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e972-e325-11ce-bfc1-08002be10318}";
const DISPLAY_CLASS: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
const DX_KEY: &str = "HKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences";
const DX_NAME: &str = "DirectXUserGlobalSettings";
/// 0.8.6 RAM: claves Run/RunOnce donde puede vivir el inicio oculto
/// de una app conocida (HKCU/HKLM + vista WOW6432). Solo nombres de la
/// lista curada del catálogo; la entrada exacta se guarda en el
/// historial antes de quitarla y Restaurar la recrea tal cual.
const RUN_KEYS: &[&str] = &[
    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
    "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
    "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
];
const TASK_TREE: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Schedule\\TaskCache\\Tree";
/// Power-saving values a network driver may expose (REG_SZ "0" = off). Only ones the driver has are changed.
const NIC_POWER: &[&str] = &["*EEE", "EEELinkAdvertisement", "EnableGreenEthernet", "GreenEthernet", "PowerSavingMode", "EnablePowerManagement", "ULPMode", "AdvancedEEE"];
/// PnPCapabilities 24 = "do not let Windows turn this device off to save power" (KB2740020).
const NIC_PNP: u32 = 24;

fn reboot_rank(r: &str) -> u8 {
    match r {
        "relogin" => 1,
        "restart" => 2,
        _ => 0,
    }
}

/// Sets one "Key=Value;" flag inside a DirectX settings string, keeping every other flag.
pub fn merge_flag(current: &str, flag: &str, value: &str) -> String {
    let mut parts: Vec<String> = current
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty() && !p.split('=').next().unwrap_or("").eq_ignore_ascii_case(flag))
        .map(String::from)
        .collect();
    parts.push(format!("{flag}={value}"));
    parts.join(";") + ";"
}

fn class_instances(key: &str) -> Vec<String> {
    reg::subkeys(key).into_iter().filter(|s| s.len() == 4 && s.chars().all(|c| c.is_ascii_digit())).map(|s| format!("{key}\\{s}")).collect()
}

fn same_value(now: &Value, want: &Value) -> bool {
    match want {
        Value::Number(_) => number_of(now) == number_of(want),
        _ => text(now) == text(want),
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn s<'a>(op: &'a Value, field: &str) -> &'a str {
    op[field].as_str().unwrap_or("")
}

/// 0.7.3: la clave de políticas de Widgets
/// (`...\Policies\Microsoft\Dsh`, HKLM en 0.7.1 y HKCU en 0.7.2) la
/// rechazó Windows con «Acceso denegado» (os error 5) en la PC de
/// Tony en ambas colmenas. Una fila de historial vieja que la
/// referencia se DESCARTA sin escribirla ni borrarla nunca: ni al
/// reintentar (deshacer la fila failed anterior), ni al restaurar,
/// ni al deshacer un aplicar a medias. El resto de la fila
/// (TaskbarDa) sí se restaura a su valor anterior exacto.
pub fn is_rejected_dsh_op(op: &Value) -> bool {
    s(op, "kind") == "reg"
        && s(op, "key").to_ascii_lowercase().contains(r"\policies\microsoft\dsh")
}

fn is_rejected_dsh_entry(entry: &Value) -> bool {
    is_rejected_dsh_op(&entry["op"])
}

/// The battery-side value a power setting is written with: on a laptop
/// ("acOnly") the value that was already there is kept, so only the
/// plugged-in side changes.
pub fn wanted_dc(op: &Value, prior_dc: Option<u64>) -> u64 {
    if op["acOnly"].as_bool() == Some(true) {
        prior_dc.unwrap_or_else(|| op["dc"].as_u64().unwrap_or(0))
    } else {
        op["dc"].as_u64().unwrap_or(0)
    }
}

/// Does a power setting read back as the operation wants it?
pub fn setting_matches(op: &Value, now_ac: u64, now_dc: u64) -> bool {
    op["ac"].as_u64() == Some(now_ac)
        && (op["acOnly"].as_bool() == Some(true) || op["dc"].as_u64() == Some(now_dc))
}

fn reg_op(key: &str, name: &str, kind: &str, value: Value) -> Value {
    json!({ "kind": "reg", "key": key, "name": name, "type": kind, "value": value })
}

pub struct Change {
    pub id: String,
    pub applied_at: String,
    pub ops: Vec<Value>,
    pub reboot: String,
    /// pending | confirmed | failed | restoring
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Engine {
    db: Db,
    /// One engine operation at a time (the JS version chained a promise queue).
    turn: Arc<Mutex<()>>,
}

impl Engine {
    pub fn new(db: Db) -> Self {
        {
            let c = db.lock().unwrap();
            c.execute_batch(
                "CREATE TABLE IF NOT EXISTS tweak_changes (id TEXT PRIMARY KEY, applied_at TEXT NOT NULL, ops TEXT NOT NULL, reboot TEXT NOT NULL DEFAULT 'none', status TEXT NOT NULL DEFAULT 'confirmed', error TEXT);
                 CREATE TABLE IF NOT EXISTS engine_memory (name TEXT PRIMARY KEY, value TEXT NOT NULL);",
            )
            .expect("engine tables");
            // Columnas nuevas sobre una tabla anterior (fallan sin daño si ya están).
            let _ = c.execute("ALTER TABLE tweak_changes ADD COLUMN status TEXT NOT NULL DEFAULT 'confirmed'", []);
            let _ = c.execute("ALTER TABLE tweak_changes ADD COLUMN error TEXT", []);
        }
        Engine { db, turn: Arc::new(Mutex::new(())) }
    }

    pub fn remember(&self, name: &str, value: Option<&str>) {
        let c = self.db.lock().unwrap();
        let _ = match value {
            None => c.execute("DELETE FROM engine_memory WHERE name = ?1", params![name]),
            Some(v) => c.execute("INSERT OR REPLACE INTO engine_memory VALUES (?1, ?2)", params![name, v]),
        };
    }

    pub fn recall(&self, name: &str) -> Option<String> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT value FROM engine_memory WHERE name = ?1", params![name], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn changes(&self) -> Vec<Change> {
        let c = self.db.lock().unwrap();
        let mut stmt = c.prepare("SELECT id, applied_at, ops, reboot, status, error FROM tweak_changes ORDER BY rowid DESC").unwrap();
        stmt.query_map([], |r| {
            let ops: String = r.get(2)?;
            Ok(Change {
                id: r.get(0)?,
                applied_at: r.get(1)?,
                ops: serde_json::from_str(&ops).unwrap_or_default(),
                reboot: r.get(3)?,
                status: r.get(4)?,
                error: r.get(5)?,
            })
        })
        .unwrap()
        .flatten()
        .collect()
    }

    pub fn is_applied(&self, id: &str) -> bool {
        self.changes().iter().any(|c| c.id == id && c.status == "confirmed")
    }

    fn save_row(&self, id: &str, ops: &[Value], reboot: &str, status: &str, error: Option<&str>) -> Res<()> {
        let c = self.db.lock().unwrap();
        c.execute(
            "INSERT INTO tweak_changes (id, applied_at, ops, reboot, status, error) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET ops = excluded.ops, reboot = excluded.reboot, status = excluded.status, error = excluded.error",
            params![id, crate::store::now_iso(), serde_json::to_string(ops).unwrap_or_default(), reboot, status, error],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 0.7.4 debloat: guarda una fila de historial para un cambio
    /// que no es un tweak de registro (desinstalar una app AppX),
    /// con el mismo contrato pending-antes / confirmed-después.
    pub fn record_external(&self, id: &str, ops: &[Value], status: &str, error: Option<&str>) -> Res<()> {
        self.save_row(id, ops, "none", status, error)
    }

    fn set_status(&self, id: &str, status: &str, error: Option<&str>) {
        let c = self.db.lock().unwrap();
        let _ = c.execute("UPDATE tweak_changes SET status = ?2, error = ?3 WHERE id = ?1", params![id, status, error]);
    }

    /// Concrete operations for this PC (missing services and offline interfaces are skipped).
    pub fn expand(&self, ops: &[Value]) -> Vec<Value> {
        // 0.8.7: si SearchHost no existe en esta PC, el ajuste
        // entero no aplica («no existe en esta PC»): no se expanden
        // ni los valores de registro, para no dejar historial falso.
        if ops.iter().any(|op| s(op, "kind") == "searchHost")
            && !native::search_host_present()
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        for op in ops {
            match s(op, "kind") {
                "service" => {
                    let key = format!("{SERVICES}{}", s(op, "name"));
                    if reg::exists(&key, "Start") {
                        out.push(reg_op(&key, "Start", "dword", op["start"].clone()));
                    }
                }
                // 0.8.6 RAM: servicios de apps conocidas por nombre/
                // patrón (instancias SQL, versiones Visualize/Play
                // Games). Solo los que existen en esta PC; los
                // protegidos nunca casan (catalog::service_matches).
                "servicePattern" => {
                    for name in reg::subkeys("HKLM\\SYSTEM\\CurrentControlSet\\Services") {
                        if catalog::service_matches(op, &name) {
                            let key = format!("{SERVICES}{name}");
                            if reg::exists(&key, "Start") {
                                out.push(reg_op(&key, "Start", "dword", op["start"].clone()));
                            }
                        }
                    }
                }
                // 0.8.6 RAM: entrada Run/RunOnce conocida que existe
                // de verdad -> quitarla (value null); si no existe,
                // no se expande y el ajuste sale «no detectado».
                "runEntry" => {
                    let names: Vec<&str> = op["names"].as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                        .unwrap_or_default();
                    for key in RUN_KEYS {
                        for name in &names {
                            if reg::exists(key, name) {
                                out.push(reg_op(key, name, "sz", Value::Null));
                            }
                        }
                    }
                }
                // 0.8.6 RAM: tarea programada conocida que existe.
                "task" => {
                    let paths: Vec<&str> = op["paths"].as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                        .unwrap_or_default();
                    for path in paths {
                        if crate::sys::task::enabled(path).is_some() {
                            out.push(json!({ "kind": "task", "path": path }));
                        }
                    }
                }
                // 0.8.6 RAM: tareas por carpeta+prefijo (PowerToys
                // Autorun for <usuario>, actualizadores con versión).
                // Los nombres se enumeran del TaskCache; el estado se
                // lee con schtasks (XML, sin depender del idioma).
                "taskPattern" => {
                    let folder = s(op, "folder");
                    let prefixes: Vec<&str> = op["prefixes"].as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                        .unwrap_or_default();
                    let tree = if folder.is_empty() {
                        TASK_TREE.to_string()
                    } else {
                        format!("{TASK_TREE}\\{folder}")
                    };
                    for name in reg::subkeys(&tree) {
                        if prefixes.iter().any(|pre| name.to_ascii_lowercase().starts_with(&pre.to_ascii_lowercase())) {
                            let path = if folder.is_empty() { name } else { format!("{folder}\\{name}") };
                            if crate::sys::task::enabled(&path).is_some() {
                                out.push(json!({ "kind": "task", "path": path }));
                            }
                        }
                    }
                }
                "tcpInterfaces" => {
                    for sub in reg::subkeys(INTERFACES) {
                        let key = format!("{INTERFACES}\\{sub}");
                        let live = reg::values(&key).iter().any(|v| {
                            (v.name == "DhcpIPAddress" || v.name == "IPAddress") && looks_like_ipv4(&v.data) && !v.data.starts_with("0.0.0.0")
                        });
                        if live {
                            out.push(reg_op(&key, "TcpAckFrequency", "dword", json!(1)));
                            out.push(reg_op(&key, "TCPNoDelay", "dword", json!(1)));
                        }
                    }
                }
                "dxFlag" => {
                    let now = reg::get(DX_KEY, DX_NAME).unwrap_or(json!({ "exists": false }));
                    let current = if now["exists"].as_bool() == Some(true) { text(&now["value"]) } else { String::new() };
                    out.push(reg_op(DX_KEY, DX_NAME, "sz", json!(merge_flag(&current, s(op, "flag"), s(op, "value")))));
                }
                "nic" => {
                    for key in class_instances(NET_CLASS) {
                        let values = reg::values(&key);
                        let has = |n: &str| values.iter().find(|v| v.name.eq_ignore_ascii_case(n));
                        // Physical Ethernet (6) or Wi-Fi (71) only: virtual, VPN and Bluetooth adapters are left alone.
                        let if_type = has("*IfType").and_then(|v| number_of(&json!(v.data))).unwrap_or(0.0) as u32;
                        if ![6, 71].contains(&if_type) || has("NetCfgInstanceId").is_none() || has("*PhysicalMediaType").is_none() {
                            continue;
                        }
                        for name in NIC_POWER {
                            if let Some(v) = has(name) {
                                if v.reg_type == "REG_SZ" {
                                    out.push(reg_op(&key, &v.name, "sz", json!("0")));
                                }
                            }
                        }
                        out.push(reg_op(&key, "PnPCapabilities", "dword", json!(NIC_PNP)));
                    }
                }
                "displayValue" => {
                    for key in class_instances(DISPLAY_CLASS) {
                        if reg::exists(&key, s(op, "name")) {
                            out.push(reg_op(&key, s(op, "name"), "dword", op["value"].clone()));
                        }
                    }
                }
                "powerSetting" => {
                    let mut op = op.clone();
                    if native::has_battery() {
                        op["acOnly"] = json!(true);
                    }
                    out.push(op);
                }
                _ => out.push(op.clone()),
            }
        }
        out
    }

    pub fn is_performance_plan(&self, id: &str) -> bool {
        id == PLAN_HIGH || id == PLAN_ULTIMATE || self.recall("performance-plan").as_deref() == Some(id)
    }

    /// Current state of one concrete operation (what a restore would write back).
    fn read(&self, op: &Value) -> Res<Value> {
        match s(op, "kind") {
            "reg" => reg::get(s(op, "key"), s(op, "name")),
            "plan" => Ok(json!({ "active": power::active()? })),
            "powerSetting" => {
                let scheme = match op["scheme"].as_str() {
                    Some(sc) => sc.to_string(),
                    None => power::active()?,
                };
                let value = power::get_setting(&scheme, s(op, "sub"), s(op, "setting")).map(|(ac, dc)| json!({ "ac": ac, "dc": dc }));
                Ok(json!({ "scheme": scheme, "value": value }))
            }
            "dns" => {
                // A NameServer value means DNS typed in by hand; empty means it comes from DHCP.
                let key = format!("{INTERFACES}\\{{{}}}", s(op, "guid").trim_matches(|c| c == '{' || c == '}'));
                let saved = reg::get(&key, "NameServer")?;
                let servers: Vec<String> = if saved["exists"].as_bool() == Some(true) {
                    text(&saved["value"]).split([' ', ',']).filter(|x| !x.is_empty()).map(String::from).collect()
                } else {
                    Vec::new()
                };
                Ok(json!({ "servers": servers }))
            }
            "searchHost" => {
                let pids = native::search_host_pids();
                Ok(json!({ "running": !pids.is_empty(), "count": pids.len() }))
            }
            "task" => {
                let enabled = crate::sys::task::enabled(s(op, "path"))
                    .ok_or_else(|| format!("task-not-found {}", s(op, "path")))?;
                Ok(json!({ "enabled": enabled }))
            }
            _ => Err("unknown-op".into()),
        }
    }

    fn matches(&self, op: &Value) -> Res<bool> {
        match s(op, "kind") {
            "reg" => {
                let now = reg::get(s(op, "key"), s(op, "name"))?;
                let exists = now["exists"].as_bool() == Some(true);
                Ok(if op["value"].is_null() { !exists } else { exists && same_value(&now["value"], &op["value"]) })
            }
            "plan" => Ok(self.is_performance_plan(&power::active()?)),
            "powerSetting" => {
                let now = self.read(op)?;
                let v = &now["value"];
                Ok(!v.is_null()
                    && setting_matches(
                        op,
                        v["ac"].as_u64().unwrap_or(u64::MAX),
                        v["dc"].as_u64().unwrap_or(u64::MAX),
                    ))
            }
            "dns" => {
                let now = self.read(op)?;
                Ok(now["servers"] == op["servers"])
            }
            // Aplicado = tarea deshabilitada.
            "task" => Ok(crate::sys::task::enabled(s(op, "path")) == Some(false)),
            // Aplicado = SearchHost no está residente.
            "searchHost" => Ok(native::search_host_pids().is_empty()),
            _ => Ok(false),
        }
    }

    fn set_dns(index: u64, servers: &[String]) -> Res<()> {
        let list = if servers.is_empty() {
            "-ResetServerAddresses".to_string()
        } else {
            let clean: Vec<String> = servers.iter().map(|x| sys::quote(&x.chars().filter(|c| c.is_ascii_hexdigit() || *c == '.' || *c == ':').collect::<String>())).collect();
            format!("-ServerAddresses {}", clean.join(","))
        };
        sys::ps(&format!("Set-DnsClientServerAddress -InterfaceIndex {index} {list}; Clear-DnsClientCache; ConvertTo-Json $true"), 60).map(|_| ())
    }

    /// The best performance plan on this PC, created from the hidden built-in ones when missing.
    /// Returns (id, created).
    pub fn performance_plan(&self) -> Res<(String, Option<String>)> {
        let listed: Vec<String> = power::plans()?.into_iter().map(|p| p.id).collect();
        if let Some(known) = self.recall("performance-plan") {
            if listed.contains(&known) {
                return Ok((known, None));
            }
        }
        // Ultimate Performance is meant for workstations and runs hot on
        // battery PCs: laptops get High performance first, desktops
        // Ultimate first.
        let order = if native::has_battery() {
            [PLAN_HIGH, PLAN_ULTIMATE]
        } else {
            [PLAN_ULTIMATE, PLAN_HIGH]
        };
        if let Some(plan) = order.iter().find(|plan| listed.iter().any(|p| p == *plan)) {
            return Ok((plan.to_string(), None));
        }
        for plan in order {
            if let Some(id) = power::duplicate(plan) {
                return Ok((id.clone(), Some(id)));
            }
        }
        Err("no-performance-plan".into())
    }

    fn write(&self, op: &Value, prior: &Value) -> Res<Value> {
        match s(op, "kind") {
            "reg" => {
                if op["value"].is_null() {
                    reg::remove(s(op, "key"), s(op, "name"))?;
                } else {
                    reg::set(s(op, "key"), s(op, "name"), s(op, "type"), &op["value"])?;
                }
                Ok(json!({}))
            }
            "plan" => {
                let (id, created) = self.performance_plan()?;
                if let Some(c) = &created {
                    self.remember("performance-plan", Some(c));
                }
                power::activate(&id)?;
                Ok(json!({ "after": id, "created": created }))
            }
            "powerSetting" => {
                if prior["value"].is_null() {
                    return Ok(json!({ "skipped": true }));
                }
                let scheme = s(prior, "scheme");
                let dc = wanted_dc(op, prior["value"]["dc"].as_u64());
                power::set_setting(scheme, s(op, "sub"), s(op, "setting"), op["ac"].as_u64().unwrap_or(0), dc)?;
                Ok(json!({ "scheme": scheme }))
            }
            "dns" => {
                let servers: Vec<String> = serde_json::from_value(op["servers"].clone()).unwrap_or_default();
                Self::set_dns(op["index"].as_u64().unwrap_or(0), &servers)?;
                Ok(json!({}))
            }
            "task" => {
                crate::sys::task::set_enabled(s(op, "path"), false)?;
                Ok(json!({}))
            }
            "searchHost" => {
                // Solo SearchHost.exe, nunca Explorer. El resultado
                // queda en el historial: si Windows lo relanza al
                // invocar la búsqueda, se dice, no se finge.
                let (killed, still) = native::terminate_search_host();
                crate::store::diag_log(&format!(
                    "gaming: SearchHost terminado al aplicar: {killed} procesos, sigue vivo: {still}"));
                Ok(json!({ "killed": killed, "stillRunning": still }))
            }
            _ => Err("unknown-op".into()),
        }
    }

    /// Writes back what was there before (a value that did not exist is removed again).
    fn undo(&self, entry: &Value) -> Res<()> {
        // Fila vieja de Widgets: la entrada Dsh se descarta, jamás se escribe.
        if is_rejected_dsh_entry(entry) {
            crate::store::diag_log("gaming: entrada Dsh de políticas descartada sin escribir (fila vieja de Widgets)");
            return Ok(());
        }
        let (op, prior, result) = (&entry["op"], &entry["prior"], &entry["result"]);
        if result["skipped"].as_bool() == Some(true) {
            return Ok(());
        }
        match s(op, "kind") {
            "reg" => {
                if prior["exists"].as_bool() == Some(true) {
                    reg::set(s(op, "key"), s(op, "name"), s(prior, "type"), &prior["value"])?;
                } else {
                    reg::remove(s(op, "key"), s(op, "name"))?;
                    // Keys created only for ourselves (a QoS policy) go away with their last value.
                    if op["cleanup"].as_bool() == Some(true) {
                        reg::drop_if_empty(s(op, "key"))?;
                    }
                }
            }
            "plan" => {
                if power::active()? == s(result, "after") {
                    power::activate(s(prior, "active"))?;
                }
                if let Some(created) = result["created"].as_str() {
                    if power::active()? != created {
                        power::remove(created);
                        if self.recall("performance-plan").as_deref() == Some(created) {
                            self.remember("performance-plan", None);
                        }
                    }
                }
            }
            "powerSetting" => {
                let scheme = s(prior, "scheme");
                if power::plans()?.iter().any(|p| p.id == scheme) {
                    let v = &prior["value"];
                    power::set_setting(scheme, s(op, "sub"), s(op, "setting"), v["ac"].as_u64().unwrap_or(0), v["dc"].as_u64().unwrap_or(0))?;
                }
            }
            "dns" => {
                let servers: Vec<String> = serde_json::from_value(prior["servers"].clone()).unwrap_or_default();
                Self::set_dns(op["index"].as_u64().unwrap_or(0), &servers)?;
            }
            // Restaurar no relanza SearchHost a la fuerza: los
            // valores vuelven a su estado anterior exacto y Windows
            // lo abre al invocar la búsqueda o al iniciar sesión.
            "searchHost" => {}
            // Restaurar la tarea a su estado anterior exacto.
            "task" => {
                crate::sys::task::set_enabled(
                    s(op, "path"),
                    prior["enabled"].as_bool().unwrap_or(true),
                )?;
            }
            _ => {}
        }
        Ok(())
    }

    /// ¿El valor actual ya es el anterior guardado? (verificación al restaurar)
    fn verify_restored(&self, entry: &Value) -> Res<bool> {
        // Descartada = restaurada a efectos de la fila: no se relee ni
        // se exige nada de la clave rechazada.
        if is_rejected_dsh_entry(entry) {
            return Ok(true);
        }
        let (op, prior, result) = (&entry["op"], &entry["prior"], &entry["result"]);
        if result["skipped"].as_bool() == Some(true) {
            return Ok(true);
        }
        match s(op, "kind") {
            "reg" => {
                let now = reg::get(s(op, "key"), s(op, "name"))?;
                let exists = now["exists"].as_bool() == Some(true);
                if prior["exists"].as_bool() == Some(true) {
                    Ok(exists && same_value(&now["value"], &prior["value"]))
                } else {
                    // No existía antes: restaurar significa que ya no existe.
                    Ok(!exists)
                }
            }
            "plan" => {
                let active = power::active()?;
                Ok(active == s(prior, "active") || active != s(result, "after"))
            }
            "powerSetting" => {
                if prior["value"].is_null() {
                    return Ok(true);
                }
                let scheme = s(prior, "scheme");
                if !power::plans()?.iter().any(|p| p.id == scheme) {
                    return Ok(true);
                }
                let mut o = op.clone();
                o["scheme"] = json!(scheme);
                let now = self.read(&o)?;
                Ok(now["value"]["ac"] == prior["value"]["ac"] && now["value"]["dc"] == prior["value"]["dc"])
            }
            "dns" => {
                let now = self.read(op)?;
                Ok(now["servers"] == prior["servers"])
            }
            "task" => Ok(crate::sys::task::enabled(s(op, "path"))
                == prior["enabled"].as_bool()),
            // Sin forzar el relanzamiento: restaurado = valores
            // anteriores (verificados en sus entradas).
            "searchHost" => Ok(true),
            _ => Ok(true),
        }
    }

    /// Applies one definition; on any failure the operations already written are undone.
    fn apply_one(&self, id: &str, ops: &[Value], reboot: &str) -> Res<()> {
        // Un intento anterior fallido/pendiente se deshace primero, para que
        // los valores «anteriores» que capturemos sean los de verdad.
        if let Some(old) = self.changes().into_iter().find(|c| c.id == id && c.status != "confirmed") {
            let _ = self.restore_row(&old);
        }
        // Defensa en profundidad: ninguna op Dsh de políticas llega a
        // escribirse aunque un catálogo viejo la trajera.
        let concrete: Vec<Value> = self.expand(ops).into_iter()
            .filter(|op| !is_rejected_dsh_op(op)).collect();
        if concrete.is_empty() {
            return Err("not-applicable".into());
        }
        // 1) Capturar TODOS los valores anteriores y guardarlos en SQLite
        //    (pending) ANTES de escribir el primer valor.
        let mut entries: Vec<Value> = Vec::new();
        for op in &concrete {
            let prior = self.read(op)?;
            entries.push(json!({ "op": op, "prior": prior, "result": {} }));
        }
        self.save_row(id, &entries, reboot, "pending", None)?;
        // 2) Escribir y verificar releyendo, guardando el resultado de cada
        //    operación en cuanto se confirma.
        let outcome = (|| -> Res<()> {
            for i in 0..entries.len() {
                let op = entries[i]["op"].clone();
                let prior = entries[i]["prior"].clone();
                let result = self.write(&op, &prior)?;
                entries[i]["result"] = result.clone();
                self.save_row(id, &entries, reboot, "pending", None)?;
                // SearchHost: terminarlo es el efecto visible, pero
                // Windows puede relanzarlo al invocar la búsqueda;
                // eso queda registrado en result.stillRunning y no
                // deshace los valores ya verificados releyendo.
                if result["skipped"].as_bool() != Some(true)
                    && s(&op, "kind") != "searchHost" {
                    let check = if s(&op, "kind") == "powerSetting" {
                        let mut o = op.clone();
                        o["scheme"] = result["scheme"].clone();
                        o
                    } else {
                        op.clone()
                    };
                    if !self.matches(&check)? {
                        return Err("not-verified".into());
                    }
                }
            }
            Ok(())
        })();
        match outcome {
            Ok(()) => self.save_row(id, &entries, reboot, "confirmed", None),
            Err(error) => {
                // Deshacer lo escrito; la fila queda failed y visible, con el
                // error, para reintentar o restaurar desde la UI.
                for entry in entries.iter().rev() {
                    if !entry["result"].as_object().is_some_and(|o| o.is_empty()) {
                        let _ = self.undo(entry);
                    }
                }
                self.save_row(id, &entries, reboot, "failed", Some(&error))?;
                Err(error)
            }
        }
    }

    fn tweak_state(&self, tweak: &Tweak, row_status: Option<&str>) -> &'static str {
        match row_status {
            Some("confirmed") => return "applied",
            Some("pending") | Some("restoring") => return "pending",
            Some("failed") => return "failed",
            _ => {}
        }
        let concrete = self.expand(&tweak.ops);
        if concrete.is_empty() {
            "unsupported"
        } else if concrete.iter().all(|op| self.matches(op).unwrap_or(false)) {
            "native"
        } else {
            "off"
        }
    }

    pub fn status(&self) -> Value {
        let _turn = self.turn.lock().unwrap();
        let changes = self.changes();
        let tweaks = catalog::tweaks();
        let states: Vec<&'static str> = std::thread::scope(|scope| {
            let handles: Vec<_> = tweaks
                .iter()
                .map(|t| {
                    let row_status = changes.iter().find(|c| c.id == t.id).map(|c| c.status.clone());
                    scope.spawn(move || self.tweak_state(t, row_status.as_deref()))
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap_or("off")).collect()
        });
        let laptop = native::has_battery();
        let rows: Vec<Value> = tweaks
            .iter()
            .zip(states)
            .map(|(t, state)| {
                json!({
                    "id": t.id, "group": t.group, "risk": t.risk, "risk_level": catalog::risk_level(t),
                    "gated": catalog::is_gated(t.id), "note_es": catalog::note_es(t.id),
                    "recommended": t.recommended && !(laptop && catalog::LAPTOP_CAUTION.contains(&t.id)),
                    "detail": crate::explain::of(t.id).map(|e| json!([e.es, e.en])),
                    "effects": crate::explain::of(t.id).map(|e| e.effects).unwrap_or(&[]),
                    "reboot": t.reboot,
                    "es": t.es, "en": t.en, "state": state,
                    "error": changes.iter().find(|c| c.id == t.id).and_then(|c| c.error.clone()),
                    "applied_at": changes.iter().find(|c| c.id == t.id).map(|c| c.applied_at.clone())
                })
            })
            .collect();
        let list: Vec<Value> = changes.iter().map(|c| json!({ "id": c.id, "applied_at": c.applied_at, "reboot": c.reboot, "count": c.ops.len(), "status": c.status, "error": c.error })).collect();
        let presets = json!({
            "seguro": catalog::preset_ids("seguro"),
            "equilibrado": catalog::preset_ids("equilibrado"),
            "extremo": catalog::preset_ids("extremo"),
        });
        let groups: Vec<Value> = catalog::GROUPS.iter().map(|(id, es, en)| json!({ "id": id, "es": es, "en": en })).collect();
        json!({ "tweaks": rows, "changes": list, "groups": groups, "presets": presets, "laptop": laptop })
    }

    pub fn apply(&self, ids: &[String]) -> Value {
        let _turn = self.turn.lock().unwrap();
        let mut applied = Vec::new();
        let mut already = Vec::new();
        let mut failed = Vec::new();
        let mut reboot = "none";
        let existing: Vec<String> = self.changes().into_iter().filter(|c| c.status == "confirmed").map(|c| c.id).collect();
        crate::store::diag_log(&format!(
            "gaming: aplicar {} tweaks: {} (motor {})",
            ids.len(), ids.join(","), env!("CARGO_PKG_VERSION")));
        // Catalog order: the power plan first, so per-plan settings land in the new plan.
        for tweak in catalog::tweaks().iter().filter(|t| ids.iter().any(|i| i == t.id)) {
            if existing.iter().any(|e| e == tweak.id) {
                // Ya aplicado por Novanner: se dice, no se salta en silencio.
                already.push(tweak.id);
                crate::store::diag_log(&format!("gaming: {} ya estaba aplicado", tweak.id));
                continue;
            }
            match self.apply_one(tweak.id, &tweak.ops, tweak.reboot) {
                Ok(()) => {
                    applied.push(tweak.id);
                    crate::store::diag_log(&format!("gaming: {} aplicado y verificado (historial guardado antes de escribir)", tweak.id));
                    if reboot_rank(tweak.reboot) > reboot_rank(reboot) {
                        reboot = tweak.reboot;
                    }
                }
                Err(error) => {
                    crate::store::diag_log(&format!("gaming: {} FALLÓ: {error}", tweak.id));
                    failed.push(json!({ "id": tweak.id, "error": error }));
                }
            }
        }
        // Ids que no existen en el catálogo: fallo visible, nunca silencio.
        for id in ids {
            if !catalog::tweaks().iter().any(|t| t.id == id) {
                failed.push(json!({ "id": id, "error": "unknown-tweak" }));
            }
        }
        crate::store::diag_log(&format!(
            "gaming: resultado aplicar: {} aplicados, {} ya estaban, {} fallaron",
            applied.len(), already.len(), failed.len()
        ));
        json!({ "applied": applied, "already": already, "failed": failed, "reboot": reboot })
    }

    /// Applies an ad-hoc change (a game, a DNS). False if it was already applied.
    pub fn apply_custom(&self, id: &str, ops: &[Value], reboot: &str) -> Res<bool> {
        let _turn = self.turn.lock().unwrap();
        if self.is_applied(id) {
            return Ok(false);
        }
        self.apply_one(id, ops, reboot)?;
        Ok(true)
    }

    fn restore_row(&self, row: &Change) -> Res<()> {
        self.set_status(&row.id, "restoring", None);
        let outcome = (|| -> Res<()> {
            for entry in row.ops.iter().rev() {
                self.undo(entry)?;
                if !self.verify_restored(entry)? {
                    return Err("restore-not-verified".into());
                }
            }
            Ok(())
        })();
        match outcome {
            Ok(()) => {
                let c = self.db.lock().unwrap();
                c.execute("DELETE FROM tweak_changes WHERE id = ?1", params![row.id]).map_err(|e| e.to_string())?;
                Ok(())
            }
            Err(error) => {
                // La fila se queda, marcada failed: la UI lo muestra y se
                // puede reintentar la restauración.
                self.set_status(&row.id, "failed", Some(&error));
                Err(error)
            }
        }
    }

    pub fn restore(&self, id: &str) -> Res<bool> {
        // 0.7.4 debloat: no hay restauración automática del paquete;
        // decirlo, nunca fingir que volvió.
        if id.starts_with("debloat:") {
            return Err("debloat-sin-restauracion: la app se reinstala desde Microsoft Store".into());
        }
        let _turn = self.turn.lock().unwrap();
        match self.changes().into_iter().find(|c| c.id == id) {
            Some(row) => self.restore_row(&row).map(|_| true),
            None => Ok(false),
        }
    }

    pub fn restore_all(&self) -> Value {
        let _turn = self.turn.lock().unwrap();
        let changes = self.changes();
        // Las filas de debloat no se restauran (volver = Microsoft
        // Store): se nombran aparte, nunca como restauradas ni como
        // fallidas.
        let skipped_debloat: Vec<&str> = changes.iter()
            .filter(|row| row.id.starts_with("debloat:"))
            .map(|row| row.id.as_str()).collect();
        let failed: Vec<Value> = changes
            .iter()
            .filter(|row| !row.id.starts_with("debloat:"))
            .filter_map(|row| self.restore_row(row).err().map(|e| json!({ "id": row.id, "error": e })))
            .collect();
        json!({ "failed": failed, "skippedDebloat": skipped_debloat })
    }
}

fn looks_like_ipv4(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|t| {
        let parts: Vec<&str> = t.split('.').collect();
        parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_flag_keeps_other_flags() {
        assert_eq!(merge_flag("VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;", "SwapEffectUpgradeEnable", "1"), "VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;");
        assert_eq!(merge_flag("", "A", "1"), "A=1;");
    }

    fn test_engine() -> Engine {
        let db: Db = std::sync::Arc::new(Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        Engine::new(db)
    }

    #[test]
    fn history_is_saved_before_writing_and_failure_stays_visible() {
        // En Linux el registro es un stub que falla al escribir: el intento
        // debe dejar fila failed con el valor anterior ya capturado, nunca
        // fingir que quedó aplicado.
        let engine = test_engine();
        let ops = vec![json!({"kind":"reg","key":"HKCU\\Software\\NovannerTest","name":"X","type":"dword","value":1})];
        assert!(engine.apply_custom("test-tweak", &ops, "none").is_err());
        let rows = engine.changes();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "failed");
        assert_eq!(rows[0].ops[0]["prior"]["exists"], json!(false));
        assert!(!engine.is_applied("test-tweak"));
    }

    #[test]
    fn apply_reports_applied_already_and_failed_separately() {
        // Un tweak ya confirmado no marca todo el lote: se reporta en
        // «already», el desconocido en «failed» con su error, y el resto
        // se intenta igual (en Linux el registro falla al escribir).
        let engine = test_engine();
        engine.save_row("game-mode", &[], "none", "confirmed", None).unwrap();
        let result = engine.apply(&[
            "game-mode".into(),
            "menu-delay".into(),
            "inventado".into(),
        ]);
        assert_eq!(result["already"], json!(["game-mode"]));
        assert_eq!(result["applied"], json!([]));
        let failed = result["failed"].as_array().unwrap();
        assert!(failed.iter().any(|f| f["id"] == "menu-delay"), "{failed:?}");
        assert!(failed.iter().any(|f| f["id"] == "inventado"
            && f["error"] == "unknown-tweak"), "{failed:?}");
        // El intento fallido dejó historial (antes de escribir), visible.
        assert!(engine.changes().iter().any(|c| c.id == "menu-delay"
            && c.status == "failed" && !c.ops.is_empty()));
    }

    #[test]
    fn restore_of_missing_value_verifies_absence() {
        // Restaurar un valor que no existía = que siga sin existir.
        let engine = test_engine();
        let ops = vec![json!({"kind":"reg","key":"HKCU\\Software\\NovannerTest","name":"Y","type":"dword","value":1})];
        let _ = engine.apply_custom("test-tweak-2", &ops, "none");
        assert_eq!(engine.restore("test-tweak-2"), Ok(true));
        assert!(engine.changes().is_empty());
    }

    #[test]
    fn filas_viejas_de_widgets_con_dsh_se_descartan_sin_escribir() {
        // 0.7.3: fila failed de 0.7.1 (HKLM Dsh) y de 0.7.2 (TaskbarDa
        // + HKCU Dsh) con prior exists=true: restaurar/reintentar NO
        // debe escribir la clave rechazada. En Linux reg::set falla
        // siempre («windows-only»), así que si el descarte no
        // funcionara, restore devolvería Err; con descarte, la fila
        // se borra y TaskbarDa se restaura (remove = Ok en el stub).
        let engine = test_engine();
        let entries = vec![
            json!({"op": {"kind":"reg","key":r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced","name":"TaskbarDa","type":"dword","value":0},
                   "prior": {"exists": false}, "result": {}}),
            json!({"op": {"kind":"reg","key":r"HKCU\SOFTWARE\Policies\Microsoft\Dsh","name":"AllowNewsAndInterests","type":"dword","value":0},
                   "prior": {"exists": true, "type": "dword", "value": 1}, "result": {}}),
            json!({"op": {"kind":"reg","key":r"HKLM\SOFTWARE\Policies\Microsoft\Dsh","name":"AllowNewsAndInterests","type":"dword","value":0},
                   "prior": {"exists": true, "type": "dword", "value": 1}, "result": {}}),
        ];
        engine.save_row("widgets-off", &entries, "relogin", "failed", Some("reg-write: Acceso denegado. (os error 5)")).unwrap();
        assert_eq!(engine.restore("widgets-off"), Ok(true));
        assert!(engine.changes().is_empty(), "la fila vieja debe quedar descartada/restaurada");
        // Y el filtro de ops reconoce ambas colmenas, sin tocar otras Policies.
        assert!(is_rejected_dsh_op(&json!({"kind":"reg","key":r"HKLM\SOFTWARE\Policies\Microsoft\Dsh"})));
        assert!(is_rejected_dsh_op(&json!({"kind":"reg","key":r"HKCU\software\policies\microsoft\dsh"})));
        assert!(!is_rejected_dsh_op(&json!({"kind":"reg","key":r"HKLM\SOFTWARE\Policies\Microsoft\Edge"})));
        assert!(!is_rejected_dsh_op(&json!({"kind":"reg","key":r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"})));
    }

    #[test]
    fn catalog_presets_exclude_gated_and_vbs() {
        for preset in ["seguro", "equilibrado"] {
            for id in catalog::preset_ids(preset) {
                assert!(!catalog::is_gated(id), "{preset} incluye con candado {id}");
            }
        }
        assert!(!catalog::preset_ids("extremo").contains(&"memory-integrity-off"));
        assert_eq!(catalog::tweaks().len(), 73);
    }

    #[test]
    fn ac_only_keeps_dc_value() {
        let ac_only = json!({ "kind": "powerSetting", "ac": 100, "dc": 100, "acOnly": true });
        let both = json!({ "kind": "powerSetting", "ac": 100, "dc": 100 });
        assert_eq!(wanted_dc(&ac_only, Some(5)), 5);
        assert_eq!(wanted_dc(&ac_only, None), 100);
        assert_eq!(wanted_dc(&both, Some(5)), 100);
        assert!(setting_matches(&ac_only, 100, 5));
        assert!(!setting_matches(&both, 100, 5));
    }

    #[test]
    fn ram_no_detectado_no_se_aplica_ni_finge() {
        // 0.8.6 en Linux (sin registro/servicios/tareas): todo el
        // grupo RAM se expande a nada = «no detectado», aplicar
        // devuelve not-applicable visible y no deja historial falso.
        let engine = test_engine();
        for tweak in catalog::tweaks().iter().filter(|t| t.group == "ram") {
            assert!(engine.expand(&tweak.ops).is_empty(), "{}", tweak.id);
            assert_eq!(engine.tweak_state(tweak, None), "unsupported", "{}", tweak.id);
        }
        let result = engine.apply(&["sql-server-manual".into(), "powertoys-inicio-off".into(), "buscar-ventana-off".into()]);
        assert_eq!(result["applied"], json!([]));
        let failed = result["failed"].as_array().unwrap();
        assert_eq!(failed.len(), 3);
        assert!(failed.iter().all(|f| f["error"] == "not-applicable"), "{failed:?}");
        assert!(engine.changes().is_empty());
    }

    #[test]
    fn ipv4_detection() {
        assert!(looks_like_ipv4("192.168.1.20"));
        assert!(!looks_like_ipv4(""));
    }
}

//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Resolutores DNS públicos y adaptadores activos, basado en Bear
//! Performance, de Bear Client y Saayk (MIT); ver `LICENSE-BEAR`.
//! Sin benchmark: la página no hace red. El cambio de DNS va por el motor
//! (historial + restauración) y con candado en la UI.

use crate::sys::{self, Res};
use serde_json::{json, Value};

pub struct Resolver {
    pub id: &'static str,
    pub name: &'static str,
    pub servers: [&'static str; 2],
}

pub const RESOLVERS: &[Resolver] = &[
    Resolver { id: "cloudflare", name: "Cloudflare", servers: ["1.1.1.1", "1.0.0.1"] },
    Resolver { id: "google", name: "Google", servers: ["8.8.8.8", "8.8.4.4"] },
    Resolver { id: "quad9", name: "Quad9", servers: ["9.9.9.9", "149.112.112.112"] },
    Resolver { id: "opendns", name: "OpenDNS", servers: ["208.67.222.222", "208.67.220.220"] },
    Resolver { id: "adguard", name: "AdGuard", servers: ["94.140.14.14", "94.140.15.15"] },
];

/// Adapters carrying the default route, with their current IPv4 DNS.
fn active_adapters() -> Vec<Value> {
    let rows = sys::ps(
        r#"
    $idx = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.NextHop -ne '0.0.0.0' } | ForEach-Object { $_.InterfaceIndex }) | Select-Object -Unique
    $out = foreach ($a in Get-NetAdapter | Where-Object { $_.Status -eq 'Up' -and $idx -contains $_.ifIndex }) {
      $dns = (Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue).ServerAddresses
      @{ index = $a.ifIndex; guid = [string]$a.InterfaceGuid; name = $a.Name; dns = @($dns) }
    }
    ConvertTo-Json -Compress -Depth 4 -InputObject @($out)"#,
        30,
    );
    match rows {
        Ok(Value::Array(a)) => a,
        _ => Vec::new(),
    }
}

/// One engine "dns" op per active adapter.
pub fn dns_ops(servers: &[&str]) -> Res<Vec<Value>> {
    let adapters = active_adapters();
    if adapters.is_empty() {
        return Err("no-adapter".into());
    }
    Ok(adapters
        .iter()
        .map(|a| json!({ "kind": "dns", "index": a["index"], "guid": a["guid"].as_str().unwrap_or("").to_lowercase(), "name": a["name"], "servers": servers }))
        .collect())
}

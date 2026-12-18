//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Resolutores DNS públicos y adaptadores activos, basado en Bear
//! Performance, de Bear Client y Saayk (MIT); ver `LICENSE-BEAR`.
//! Sin benchmark DNS automático (a diferencia de Bear): la página no
//! hace red al abrirse. El único tráfico es el ping que el usuario
//! pulsa, a un host de la lista cerrada `PING_TARGETS` y anunciado en
//! el botón antes de pulsar. El cambio de DNS va por el motor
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

/// Adaptadores activos con su DNS actual y la puerta de enlace, solo
/// lectura local (sin ping ni consultas DNS): lo que la subpestaña Red
/// muestra antes de que el usuario pulse nada.
pub fn adapters_snapshot() -> Value {
    let rows = sys::ps(
        r#"
    $route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue |
      Where-Object { $_.NextHop -ne '0.0.0.0' } | Sort-Object @{Expression={$_.RouteMetric + $_.InterfaceMetric}} | Select-Object -First 1
    $out = foreach ($a in Get-NetAdapter | Where-Object { $_.Status -eq 'Up' }) {
      $dns = (Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue).ServerAddresses
      @{ index = $a.ifIndex; name = $a.Name; description = $a.InterfaceDescription; status = [string]$a.Status; linkSpeed = [string]$a.LinkSpeed; dns = @($dns); gateway = if ($route -and $route.InterfaceIndex -eq $a.ifIndex) { $route.NextHop } else { $null } }
    }
    ConvertTo-Json -Compress -Depth 4 -InputObject @{ adapters = @($out); gateway = if ($route) { $route.NextHop } else { $null } }"#,
        30,
    );
    match rows {
        Ok(v) if v.is_object() => v,
        _ => json!({ "adapters": [], "gateway": Value::Null }),
    }
}

/// Hosts de ping permitidos: lista cerrada. `gateway` es el router del
/// usuario (se resuelve de la ruta por defecto y se muestra antes);
/// los otros dos son IP literales conocidas. Nada de hosts libres.
pub const PING_TARGETS: &[(&str, Option<&str>)] = &[
    ("gateway", None),
    ("cloudflare", Some("1.1.1.1")),
    ("google", Some("8.8.8.8")),
];

/// Ping de 4 paquetes SOLO cuando el usuario lo pulsa. Devuelve el host
/// real alcanzado y las latencias que respondieron.
pub fn ping(target: &str) -> Res<Value> {
    let (_, fixed) = PING_TARGETS
        .iter()
        .find(|(id, _)| *id == target)
        .ok_or("unknown-ping-target")?;
    // El host nunca viene del usuario: o es la constante de la lista o
    // la puerta de enlace que el propio script lee de la ruta.
    let host_expr = match fixed {
        Some(ip) => format!("'{ip}'"),
        None => "(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.NextHop -ne '0.0.0.0' } | Sort-Object @{Expression={$_.RouteMetric + $_.InterfaceMetric}} | Select-Object -First 1).NextHop".into(),
    };
    sys::ps(
        &format!(
            r#"
    $host_ = {host_expr}
    if (-not $host_) {{ ConvertTo-Json -Compress @{{ host = $null; sent = 0; latency = @() }}; return }}
    $ping = New-Object System.Net.NetworkInformation.Ping
    try {{
      $latency = @(for ($i=0; $i -lt 4; $i++) {{ $reply = $ping.Send($host_, 1000); if ($reply.Status -eq 'Success') {{ $reply.RoundtripTime }} }})
      ConvertTo-Json -Compress -InputObject @{{ host = [string]$host_; sent = 4; latency = @($latency) }}
    }} finally {{ $ping.Dispose() }}"#
        ),
        30,
    )
    .map(|mut v| {
        v["target"] = json!(target);
        v
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_targets_are_a_closed_list() {
        assert_eq!(PING_TARGETS.len(), 3);
        assert!(ping("evil.example.com").is_err());
        assert!(ping("192.168.1.1").is_err());
        assert!(ping("").is_err());
    }
}

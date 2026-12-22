//! Novanner 0.7.6: detección del equipo para el modo ligero en
//! Auto (criterio en `norbanner_config::modo_ligero`).
//!
//! Solo se lee lo que decide el modo: si hay una GPU dedicada
//! (adaptadores DXGI y su memoria de vídeo dedicada), la RAM total
//! y los hilos lógicos de CPU. Nada de esto sale del PC; el log
//! guarda el modo elegido y el motivo, con el modelo de GPU para
//! que se pueda comprobar la detección.

use norbanner_config::modo_ligero::{Hardware, es_gpu_dedicada};
use windows::Win32::{
    Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
    System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
};

/// Lo detectado, con el nombre del mejor adaptador para el log.
#[derive(Clone, Debug, Default)]
pub struct Detectado {
    pub hardware: Hardware,
    /// Nombre del adaptador que manda (el dedicado si lo hay; si
    /// no, el primero no-software). Vacío si DXGI no respondió.
    pub gpu_nombre: String,
    /// Su memoria de vídeo dedicada, en bytes.
    pub gpu_vram_bytes: u64,
}

/// Detecta el equipo una vez; el hardware no cambia en caliente
/// para esto (una eGPU enchufada después se ve al reiniciar la
/// shell, y forzar Completo siempre está a un clic).
#[must_use]
pub fn detectar() -> Detectado {
    let mut detectado = Detectado {
        hardware: Hardware {
            dedicated_gpu: None,
            ram_bytes: ram_total(),
            cpu_threads: std::thread::available_parallelism()
                .map(|n| u32::try_from(n.get()).unwrap_or(0))
                .unwrap_or(0),
        },
        gpu_nombre: String::new(),
        gpu_vram_bytes: 0,
    };
    // SAFETY: Crear la factoría DXGI y enumerar adaptadores es
    // lectura pura; cada adaptador se suelta al salir del bucle.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return detectado;
    };
    let mut hay_dedicada = false;
    let mut vistos = 0_u32;
    for indice in 0.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(indice) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        let nombre = String::from_utf16_lossy(
            &desc.Description[..desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len())],
        );
        let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
        if software {
            continue;
        }
        vistos += 1;
        let vram = desc.DedicatedVideoMemory as u64;
        let dedicada = es_gpu_dedicada(&nombre, vram, software);
        // Para el log manda la dedicada si la hay; si no, la
        // primera integrada que se vio.
        if dedicada && !hay_dedicada || detectado.gpu_nombre.is_empty() {
            detectado.gpu_nombre = nombre;
            detectado.gpu_vram_bytes = vram;
        }
        hay_dedicada |= dedicada;
    }
    // Sin ningún adaptador legible no se sabe: None, y Auto no
    // castiga por eso.
    if vistos > 0 {
        detectado.hardware.dedicated_gpu = Some(hay_dedicada);
    }
    detectado
}

fn ram_total() -> u64 {
    let mut estado = MEMORYSTATUSEX {
        dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: La estructura va inicializada con su tamaño, como
    // pide la API; solo se lee el total físico.
    if unsafe { GlobalMemoryStatusEx(&raw mut estado) }.is_ok() {
        estado.ullTotalPhys
    } else {
        0
    }
}

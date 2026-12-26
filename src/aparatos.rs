//! Lista de aparatos USB (HID) que se renueva solo cuando se conecta o desconecta algo.
//! Pedirle a cada aparato su nombre lo interrumpe un momento, y en un volante eso se nota.

use hidapi::{HidApi, HidResult};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
use windows::core::PCWSTR;

/// Lo que hay conectado, según Windows: no se le habla a ningún aparato.
fn conectados() -> Option<Vec<u16>> {
    unsafe {
        let clase = HidD_GetHidGuid();
        // Puede crecer entre una llamada y la otra.
        for _ in 0..4 {
            let mut n = 0;
            if CM_Get_Device_Interface_List_SizeW(&mut n, &clase, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return None;
            }
            let mut l = vec![0u16; n as usize];
            match CM_Get_Device_Interface_ListW(&clase, PCWSTR::null(), &mut l, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) {
                CR_SUCCESS => return Some(l),
                CR_BUFFER_SMALL => {}
                _ => return None,
            }
        }
        None
    }
}

pub struct Aparatos {
    pub api: HidApi,
    antes: Option<Vec<u16>>,
    /// Recién enchufado, un aparato puede no dar todavía su nombre: se mira una vez más.
    repasar: bool,
}

impl Aparatos {
    pub fn nuevo() -> HidResult<Self> {
        let antes = conectados();
        Ok(Self { api: HidApi::new()?, antes, repasar: false })
    }

    /// Dice si la lista se renovó.
    pub fn renovar(&mut self) -> HidResult<bool> {
        let ahora = conectados();
        let cambio = ahora.is_none() || ahora != self.antes;
        if !cambio && !self.repasar {
            return Ok(false);
        }
        self.api.refresh_devices()?;
        self.antes = ahora;
        self.repasar = cambio;
        Ok(true)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Instant;

    /// Compara mirar la lista de Windows con volver a consultar cada aparato.
    #[test]
    #[ignore]
    fn cuanto_tarda() {
        let mut a = Aparatos::nuevo().unwrap();
        for _ in 0..5 {
            let t = Instant::now();
            assert!(!a.renovar().unwrap());
            let corto = t.elapsed();
            let t = Instant::now();
            a.api.refresh_devices().unwrap();
            println!("sin cambios {corto:?}; consulta completa {:?}", t.elapsed());
        }
        let (_tx, rx) = std::sync::mpsc::channel::<()>();
        let t = Instant::now();
        for _ in 0..100 {
            let _ = rx.recv_timeout(std::time::Duration::from_millis(12));
        }
        println!("espera de 12 ms: {:?} en promedio", t.elapsed() / 100);
    }
}

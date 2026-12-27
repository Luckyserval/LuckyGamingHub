//! Marca de un mouse a partir de su número de fabricante USB y del nombre que informa.
//! Los números salen de la lista pública de linux-usb.org.

const MOUSES: &[(u16, &str)] = &[
    (0x0458, "Genius"),
    (0x046D, "Logitech"),
    (0x03F0, "HP"),
    (0x041E, "Creative"),
    (0x045E, "Microsoft"),
    (0x046A, "Cherry"),
    (0x047D, "Kensington"),
    (0x0502, "Acer"),
    (0x0543, "ViewSonic"),
    (0x056E, "Elecom"),
    (0x05AC, "Apple"),
    (0x0738, "Mad Catz"),
    (0x0951, "HyperX"),
    (0x09DA, "A4Tech / Bloody"),
    (0x0B05, "ASUS"),
    (0x0DB0, "MSI"),
    (0x1462, "MSI"),
    (0x1038, "SteelSeries"),
    (0x1048, "Targus"),
    (0x4168, "Targus"),
    (0x10F5, "Turtle Beach"),
    (0x145F, "Trust"),
    (0x15D9, "Trust"),
    (0x17EF, "Lenovo"),
    (0x187C, "Alienware"),
    (0x1AF3, "Zowie"),
    (0x1B1C, "Corsair"),
    (0x1E71, "NZXT"),
    (0x1E7D, "ROCCAT"),
    (0x1EA7, "Sharkoon"),
    (0x357D, "Sharkoon"),
    (0x24AE, "Rapoo"),
    (0x2516, "Cooler Master"),
    (0x264A, "Thermaltake"),
    (0x2717, "Xiaomi"),
    (0x320F, "Glorious"),
    (0x3367, "Endgame Gear"),
    (0x361D, "Finalmouse"),
    (0x413C, "Dell"),
];

/// Fabricantes de chips que usan muchas marcas económicas: Noga, Redragon, Havit, Marvo y otras.
/// El número no dice de cuál es.
const CHIPS: &[u16] = &[0x04CA, 0x04D9, 0x04F3, 0x0461, 0x062A, 0x093A, 0x0C45, 0x0E8F, 0x18F8, 0x1915, 0x1A2C, 0x1A81, 0x1BCF, 0x1C4F, 0x1D57, 0x248A, 0x258A, 0x25A7, 0x30FA, 0x3554];

/// Marcas que a veces vienen escritas en el nombre del aparato.
const ESCRITAS: &[&str] = &[
    "Noga", "Redragon", "Genius", "Glorious", "Havit", "Marvo", "Fantech", "T-Dagger", "Onikuma", "Attack Shark", "Ajazz", "Delux", "VGN", "VXE", "Lamzu", "Pulsar", "Ninjutso", "Darmoshark", "Machenike",
    "Motospeed", "Dareu", "Cougar", "Philips", "Trust", "Kolke", "Gamemax", "Primus", "Aula", "Zelotes", "Meetion", "HyperX", "Bloody", "Rapoo", "Speedlink", "Mionix", "Xtrfy", "Fnatic", "Ducky", "Gigabyte", "AORUS",
    "EVGA", "XPG", "Keychron", "Royal Kludge", "Zowie", "Endgame Gear", "Finalmouse", "Wooting", "Ozone", "Krom", "Mars Gaming", "Newskill", "NGS", "Targus", "Klip Xtreme", "Philco", "Noblex",
];

/// Nombre para mostrar. El texto puede venir vacío o decir solo «USB Optical Mouse».
pub fn mouse(vid: u16, n: &str) -> String {
    let n = n.trim();
    let bajo = n.to_lowercase();
    if let Some(m) = ESCRITAS.iter().find(|m| palabra(&bajo, &m.to_lowercase())) {
        return super::auriculares::con_marca(m, n);
    }
    if let Some((_, m)) = MOUSES.iter().find(|m| m.0 == vid) {
        let ya = m.split(" / ").any(|m| bajo.contains(&m.to_lowercase()));
        return if ya { n.into() } else { format!("{m} {}", if n.is_empty() { "Mouse" } else { n }) };
    }
    match n {
        "" => "Mouse genérico".into(),
        n if CHIPS.contains(&vid) => format!("Mouse genérico ({n})"),
        n => n.into(),
    }
}

/// ¿Está como palabra entera? «NGS» no es parte de «Settings».
pub fn palabra(texto: &str, p: &str) -> bool {
    texto.match_indices(p).any(|(i, _)| !texto[..i].ends_with(char::is_alphanumeric) && !texto[i + p.len()..].starts_with(char::is_alphabetic))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_mouse() {
        assert_eq!(mouse(0x0458, "Optical Mouse"), "Genius Optical Mouse");
        assert_eq!(mouse(0x0458, "Genius DX-110"), "Genius DX-110");
        assert_eq!(mouse(0x1038, ""), "SteelSeries Mouse");
        assert_eq!(mouse(0x18F8, "USB OPTICAL MOUSE"), "Mouse genérico (USB OPTICAL MOUSE)");
        assert_eq!(mouse(0x04D9, "NOGA ST-400 Gaming Mouse"), "NOGA ST-400 Gaming Mouse");
        assert_eq!(mouse(0x09DA, "Bloody V8"), "Bloody V8");
        assert_eq!(mouse(0x9999, "Settings Mouse"), "Settings Mouse");
        assert_eq!(mouse(0x9999, ""), "Mouse genérico");
    }
}

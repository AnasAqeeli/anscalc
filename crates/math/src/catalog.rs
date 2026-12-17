use super::*;
// International ES PLUS codes, CODATA 2014 (including pre-2019 SI definitions).
pub const CONSTANTS: [(&str, f64); 40] = [
    ("mp · Proton mass · kg", 1.672621898e-27),
    ("mn · Neutron mass · kg", 1.674927471e-27),
    ("me · Electron mass · kg", 9.10938356e-31),
    ("mμ · Muon mass · kg", 1.883531594e-28),
    ("a₀ · Bohr radius · m", 5.2917721067e-11),
    ("h · Planck constant · J s", 6.626070040e-34),
    ("μN · Nuclear magneton · J/T", 5.050783699e-27),
    ("μB · Bohr magneton · J/T", 9.274009994e-24),
    ("ℏ · Reduced Planck · J s", 1.054571800e-34),
    ("α · Fine-structure constant", 7.2973525664e-3),
    ("re · Classical electron radius · m", 2.8179403227e-15),
    ("λC · Compton wavelength · m", 2.4263102367e-12),
    ("γp · Proton gyromagnetic ratio · rad/s/T", 2.675221900e8),
    ("λCp · Proton Compton · m", 1.32140985396e-15),
    ("λCn · Neutron Compton · m", 1.31959090481e-15),
    ("R∞ · Rydberg constant · m⁻¹", 10973731.568508),
    ("u · Atomic mass unit · kg", 1.660539040e-27),
    ("μp · Proton magnetic moment · J/T", 1.4106067873e-26),
    ("μe · Electron magnetic moment · J/T", -9.284764620e-24),
    ("μn · Neutron magnetic moment · J/T", -9.6623650e-27),
    ("μμ · Muon magnetic moment · J/T", -4.49044826e-26),
    ("F · Faraday constant · C/mol", 96485.33289),
    ("e · Elementary charge · C", 1.6021766208e-19),
    ("NA · Avogadro constant · mol⁻¹", 6.022140857e23),
    ("k · Boltzmann constant · J/K", 1.38064852e-23),
    ("Vm · Ideal gas 273.15 K 100 kPa · m³/mol", 0.022710947),
    ("R · Molar gas constant · J/mol/K", 8.3144598),
    ("c₀ · Speed of light · m/s", 299792458.),
    ("c₁ · First radiation constant · W m²", 3.741771790e-16),
    ("c₂ · Second radiation constant · m K", 1.43877736e-2),
    ("σ · Stefan-Boltzmann · W/m²/K⁴", 5.670367e-8),
    ("ε₀ · Electric constant · F/m", 8.854187817620389e-12),
    ("μ₀ · Magnetic constant · H/m", 4e-7 * std::f64::consts::PI),
    ("Φ₀ · Magnetic flux quantum · Wb", 2.067833831e-15),
    ("g · Standard gravity · m/s²", 9.80665),
    ("G₀ · Conductance quantum · S", 7.748091731e-5),
    ("Z₀ · Vacuum impedance · Ω", 376.73031346177066),
    ("t · Celsius offset · K", 273.15),
    ("G · Gravitation · m³/kg/s²", 6.67408e-11),
    ("atm · Standard atmosphere · Pa", 101325.),
];
// Odd direction multiplier. Temperature also has an offset; calories at 15 °C.
pub const PAIRS: [(&str, &str, f64); 20] = [
    ("in", "cm", 2.54),
    ("ft", "m", 0.3048),
    ("yd", "m", 0.9144),
    ("mile", "km", 1.609344),
    ("nautical mile", "m", 1852.),
    ("acre", "m²", 4046.8564224),
    ("US gal", "L", 3.785411784),
    ("UK gal", "L", 4.54609),
    ("pc", "km", 3.085677581491367e13),
    ("km/h", "m/s", 1. / 3.6),
    ("oz", "g", 28.349523125),
    ("lb", "kg", 0.45359237),
    ("atm", "Pa", 101325.),
    ("mmHg", "Pa", 133.322387415),
    ("hp", "kW", 0.7456998715822702),
    ("kgf/cm²", "Pa", 98066.5),
    ("kgf·m", "J", 9.80665),
    ("lbf/in²", "kPa", 6.894757293168361),
    ("°F", "°C", 5. / 9.),
    ("J", "cal", 1. / 4.1858),
];
pub(super) fn lookup(name: &str, args: &[Value], at: usize) -> Answer {
    let code = args.last().ok_or_else(|| syntax(at))?.number();
    if code.fract() != 0. || !(1. ..=40.).contains(&code) {
        return Err(domain(at));
    }
    let i = code as usize - 1;
    match (name, args) {
        ("const", [_]) => Ok(Approx(CONSTANTS[i].1)),
        ("conv", [x, _]) => {
            let scale = PAIRS[i / 2].2;
            let offset = if i / 2 == 18 { 32. } else { 0. };
            Approx(if i.is_multiple_of(2) {
                (x.number() - offset) * scale
            } else {
                x.number() / scale + offset
            })
            .checked(at)
        }
        _ => Err(syntax(at)),
    }
}

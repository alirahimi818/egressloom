//! Explicit registration prevents a new research fixture from changing policy.
pub struct Pack {
    pub path: &'static str,
    pub source: &'static str,
    pub offline: bool,
}

macro_rules! pack {
    ($path:literal, $stage:ident) => {
        Pack {
            path: $path,
            source: include_str!(concat!("../../packs/", $path)),
            offline: $stage,
        }
    };
}

const OFFLINE: bool = true;
const LAB: bool = false;

pub const PACKS: &[Pack] = &[
    pack!("base/base-email.json", OFFLINE),
    pack!("base/base-git-identity.json", OFFLINE),
    pack!("base/base-secret-assignment.json", OFFLINE),
    pack!("base/base-person-label.json", OFFLINE),
    pack!("base/base-address-label.json", OFFLINE),
    pack!("country/de/de-plate.json", OFFLINE),
    pack!("country/de/de-postal.json", LAB),
    pack!("country/gb/gb-postcode.json", LAB),
    pack!("country/us/us-ssn.json", LAB),
    pack!("industry/automotive/automotive-vin.json", OFFLINE),
    pack!("industry/finance/finance-card.json", OFFLINE),
    pack!("industry/finance/finance-iban.json", OFFLINE),
    pack!("industry/finance/finance-iban-eu.json", OFFLINE),
    pack!("industry/health/health-mrn.json", LAB),
    pack!("industry/insurance/insurance-claim.json", LAB),
];

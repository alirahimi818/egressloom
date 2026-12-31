pub(super) fn luhn(candidate: &str) -> bool {
    let mut sum = 0u32;
    let mut count = 0;
    for byte in candidate.bytes().rev() {
        match byte {
            b' ' | b'-' => continue,
            b'0'..=b'9' => (),
            _ => return false,
        }
        let mut digit = u32::from(byte - b'0');
        if count % 2 == 1 {
            digit *= 2;
            if digit > 9 {
                digit -= 9;
            }
        }
        sum += digit;
        count += 1;
    }
    (13..=19).contains(&count) && sum > 0 && sum.is_multiple_of(10)
}

pub(super) fn vin_format(candidate: &str) -> bool {
    candidate.is_ascii() && candidate.bytes().any(|b| b.is_ascii_alphabetic())
}

//! The PIC compatibility date in the launch environment and rt://info (agent-process.md).

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Accept only Gregorian dates whose byte order is chronological.
fn valid_date(date: &str) -> bool {
    let [a, b, c, d, b'-', e, f, b'-', g, h] = date.as_bytes() else {
        return false;
    };
    if ![a, b, c, d, e, f, g, h].iter().all(|digit| digit.is_ascii_digit()) {
        return false;
    }
    let year = date[..4].parse::<u16>().unwrap_or_default();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let last_day = match &date[5..7] {
        "02" if leap => 29,
        "02" => 28,
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => return false,
    };
    year > 0 && (1..=last_day).contains(&date[8..].parse::<u8>().unwrap_or_default())
}

/// Ignore a malformed date without losing the rest of the run description.
pub(super) fn read_date<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(input)? {
        Value::String(date) if valid_date(&date) => Some(date),
        _ => None,
    })
}

/// Use the earliest valid compatibility date, including older launchers.
pub fn pic_version_from<'a>(
    pic: Option<&'a str>,
    legacy: Option<&'a str>,
    rt: Option<&'a str>,
) -> Option<&'a str> {
    pic.into_iter().chain(legacy).chain(rt).filter(|date| valid_date(date)).min()
}

/// Compare a single launch date with RunInfo::runtime_version.
pub fn runtime_version_from<'a>(launch: Option<&'a str>, rt: Option<&'a str>) -> Option<&'a str> {
    pic_version_from(launch, None, rt)
}

/// Whether a declared date meets the inclusive minimum.
pub fn runtime_version_at_least(version: Option<&str>, minimum: &str) -> bool {
    valid_date(minimum) && version.is_some_and(|date| valid_date(date) && date >= minimum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_declarations_are_ignored() {
        for value in [serde_json::json!(20261211), serde_json::json!("2026-02-29")] {
            assert_eq!(read_date(value).unwrap(), None);
        }
    }

    #[test]
    fn compatibility_vectors() {
        let vectors: Vec<Value> =
            serde_json::from_str(include_str!("../../../../specs/runtime-version-vectors.json"))
                .unwrap();
        for case in vectors {
            let date = pic_version_from(
                case["PIC_VERSION"].as_str(),
                case["AGRT_VERSION"].as_str(),
                case["runtimeVersion"].as_str(),
            );
            assert_eq!(date, case["version"].as_str(), "{case}");
            assert_eq!(
                runtime_version_at_least(date, case["minimum"].as_str().unwrap()),
                case["compatible"].as_bool().unwrap(),
                "{case}"
            );
        }
    }
}

//! Time-of-day helpers. Pure arithmetic on a UTC offset the caller supplies,
//! so no platform time-zone API is needed here.

/// Local `(hour, minute, second)` for a unix timestamp and UTC offset in seconds.
pub fn hms(unix: i64, utc_offset_secs: i32) -> (u32, u32, u32) {
    let local = (unix + utc_offset_secs as i64).rem_euclid(86_400) as u32;
    (local / 3600, local % 3600 / 60, local % 60)
}

pub fn format_time(unix: i64, utc_offset_secs: i32, use_24h: bool) -> String {
    let (h, m, _) = hms(unix, utc_offset_secs);
    if use_24h {
        format!("{h:02}:{m:02}")
    } else {
        let (h12, suffix) = match h {
            0 => (12, "AM"),
            1..=11 => (h, "AM"),
            12 => (12, "PM"),
            _ => (h - 12, "PM"),
        };
        format!("{h12}:{m:02} {suffix}")
    }
}

/// Fractional local hour, 0.0..24.0.
pub fn hour_f32(unix: i64, utc_offset_secs: i32) -> f32 {
    let (h, m, s) = hms(unix, utc_offset_secs);
    h as f32 + m as f32 / 60.0 + s as f32 / 3600.0
}

/// True if `hour` lies in `[start, end)`; ranges may wrap past midnight (22 -> 7).
pub fn in_hour_range(hour: f32, start: f32, end: f32) -> bool {
    if (start - end).abs() < f32::EPSILON {
        false
    } else if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_both_styles_and_offsets() {
        // 2024-01-01 00:00:00 UTC = 1704067200
        assert_eq!(format_time(1_704_067_200, 0, true), "00:00");
        assert_eq!(format_time(1_704_067_200, 0, false), "12:00 AM");
        assert_eq!(format_time(1_704_067_200, 7 * 3600, true), "07:00");
        assert_eq!(format_time(1_704_067_200 + 13 * 3600 + 5 * 60, 0, false), "1:05 PM");
        assert_eq!(format_time(1_704_067_200 + 12 * 3600, 0, false), "12:00 PM");
        assert_eq!(format_time(1_704_067_200, -5 * 3600, true), "19:00");
    }

    #[test]
    fn hour_ranges_wrap_midnight() {
        assert!(in_hour_range(23.0, 22.0, 7.0));
        assert!(in_hour_range(3.0, 22.0, 7.0));
        assert!(!in_hour_range(12.0, 22.0, 7.0));
        assert!(in_hour_range(9.0, 8.0, 17.0));
        assert!(!in_hour_range(17.0, 8.0, 17.0));
        assert!(!in_hour_range(5.0, 6.0, 6.0));
    }
}

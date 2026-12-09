const START_UNIX_SECONDS: i64 = 1_893_456_000;
const DAY_SECONDS: u32 = 86_400;

pub fn at(seconds: u32) -> String {
    let within_day = seconds % DAY_SECONDS;
    format!(
        "2030-01-{:02}T{:02}:{:02}:{:02}Z",
        1 + seconds / DAY_SECONDS,
        within_day / 3600,
        (within_day / 60) % 60,
        within_day % 60
    )
}

pub fn unix(seconds: u32) -> i64 {
    START_UNIX_SECONDS + i64::from(seconds)
}

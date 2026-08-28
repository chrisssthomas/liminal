use liminal_time::{MusicalTime, TimeError};

pub(crate) fn scale_time(
    time: MusicalTime,
    numerator: u32,
    denominator: u32,
) -> Result<MusicalTime, TimeError> {
    if denominator == 0 {
        return Err(TimeError::ZeroDenominator);
    }
    let scaled_numerator = i128::from(time.numerator()) * i128::from(numerator);
    let scaled_denominator = u64::from(time.denominator()) * u64::from(denominator);
    MusicalTime::new(
        i64::try_from(scaled_numerator).map_err(|_| TimeError::Overflow)?,
        u32::try_from(scaled_denominator).map_err(|_| TimeError::Overflow)?,
    )
}

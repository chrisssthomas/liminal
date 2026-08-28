use liminal_time::MusicalTime;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimeUpdate {
    pub(super) numerator: i64,
    pub(super) denominator: u32,
}

impl TryFrom<TimeUpdate> for MusicalTime {
    type Error = String;

    fn try_from(value: TimeUpdate) -> Result<Self, Self::Error> {
        MusicalTime::new(value.numerator, value.denominator).map_err(|error| error.to_string())
    }
}

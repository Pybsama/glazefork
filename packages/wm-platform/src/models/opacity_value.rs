use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpacityValue(pub f32);

impl OpacityValue {
  fn checked(value: f64, scale: f32) -> Option<Self> {
    // Check before narrowing so values just above the limit cannot
    // round down into range. The range also rejects NaN and infinities.
    if !(0.0..=f64::from(scale)).contains(&value) {
      return None;
    }

    #[allow(clippy::cast_possible_truncation)]
    let value = value as f32;
    Some(Self(value / scale))
  }

  #[must_use]
  pub fn to_alpha(&self) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let alpha = (self.0 * 255.0).round() as u8;
    alpha
  }

  #[must_use]
  pub fn from_alpha(alpha: u8) -> Self {
    Self(f32::from(alpha) / 255.0)
  }
}

impl Default for OpacityValue {
  fn default() -> Self {
    Self(1.0)
  }
}

impl FromStr for OpacityValue {
  type Err = crate::ParseError;

  /// Parses a decimal from 0 to 1 or a percentage from 0% to 100%.
  ///
  /// Example:
  /// ```
  /// # use wm_platform::{OpacityValue};
  /// # use std::str::FromStr;
  /// let check = OpacityValue(0.75);
  /// let parsed = OpacityValue::from_str("75%");
  /// assert_eq!(parsed.unwrap(), check);
  /// ```
  fn from_str(unparsed: &str) -> Result<Self, crate::ParseError> {
    let trimmed = unparsed.trim();
    let (number, scale) = match trimmed.strip_suffix('%') {
      Some(percent) => (percent, 100.0),
      None => (trimmed, 1.0),
    };

    number
      .parse::<f64>()
      .ok()
      .and_then(|value| Self::checked(value, scale))
      .ok_or_else(|| crate::ParseError::Opacity(unparsed.to_string()))
  }
}

/// Deserialize an `OpacityValue` from either a number or a string.
impl<'de> Deserialize<'de> for OpacityValue {
  fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
  where
    D: Deserializer<'de>,
  {
    #[derive(Deserialize)]
    #[serde(untagged, rename_all = "camelCase")]
    enum OpacityValueDe {
      Number(f64),
      String(String),
    }

    match OpacityValueDe::deserialize(deserializer)? {
      OpacityValueDe::Number(num) => {
        Self::checked(num, 1.0).ok_or_else(|| {
          serde::de::Error::custom("opacity must be between 0 and 1")
        })
      }
      OpacityValueDe::String(str) => {
        Self::from_str(&str).map_err(serde::de::Error::custom)
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_decimals_and_percentages() {
    assert_eq!(
      OpacityValue::from_str("0.75").unwrap(),
      OpacityValue(0.75)
    );
    assert_eq!(OpacityValue::from_str("75%").unwrap(), OpacityValue(0.75));
    assert_eq!(
      OpacityValue::from_str("  50%  ").unwrap(),
      OpacityValue(0.5)
    );
  }

  #[test]
  fn accepts_decimal_and_percentage_boundaries() {
    for (input, value) in
      [("0", 0.0), ("1", 1.0), ("0%", 0.0), ("100%", 1.0)]
    {
      assert_eq!(
        input.parse::<OpacityValue>().unwrap(),
        OpacityValue(value)
      );
    }
  }

  #[test]
  fn rejects_invalid_opacity_without_losing_the_input() {
    for input in [
      "",
      "abc",
      "75%%%",
      "NaN",
      "inf",
      "-inf",
      "NaN%",
      "-10%",
      "150%",
      "-0.1",
      "1.5",
      "1.00000001",
      "  100.000001%  ",
    ] {
      assert!(
        matches!(
          input.parse::<OpacityValue>(),
          Err(crate::ParseError::Opacity(original)) if original == input
        ),
        "{input}"
      );
      let json = serde_json::to_string(input).unwrap();
      assert!(
        serde_json::from_str::<OpacityValue>(&json).is_err(),
        "{input}"
      );
    }
  }

  #[test]
  fn rejects_out_of_range_and_non_finite_numbers() {
    use serde::de::value::{Error, F64Deserializer};

    for value in [
      -0.1,
      -1e-50,
      1.5,
      1.00000001,
      f64::NAN,
      f64::INFINITY,
      f64::NEG_INFINITY,
    ] {
      let number = F64Deserializer::<Error>::new(value);
      assert!(OpacityValue::deserialize(number).is_err(), "{value}");
    }
  }

  #[test]
  fn deserializes_from_number_and_string() {
    assert_eq!(
      serde_json::from_str::<OpacityValue>("0.4").unwrap(),
      OpacityValue(0.4)
    );
    assert_eq!(
      serde_json::from_str::<OpacityValue>("\"40%\"").unwrap(),
      OpacityValue(0.4)
    );
  }

  #[test]
  fn converts_between_alpha_and_fraction() {
    assert_eq!(OpacityValue(1.0).to_alpha(), 255);
    assert_eq!(OpacityValue(0.0).to_alpha(), 0);
    assert_eq!(OpacityValue(0.5).to_alpha(), 128);
    assert_eq!(OpacityValue::from_alpha(255), OpacityValue(1.0));
    assert_eq!(OpacityValue::from_alpha(0), OpacityValue(0.0));
  }
}

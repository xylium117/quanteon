//! Optional ecosystem integrations (`qdata`, `qallocation`, `qexec`).

#[cfg(feature = "qdata")]
pub mod qdata_adapter {
    use crate::error::{CalibrationError, Result};
    use crate::problem::CalibrationData;

    /// Convert `qdata::types::Bar` close prices into log-returns `CalibrationData::Univariate`.
    pub fn log_returns_from_bars(bars: &[qdata::types::Bar]) -> Result<CalibrationData> {
        if bars.len() < 2 {
            return Err(CalibrationError::InvalidData(
                "Need >= 2 bars to compute log returns".to_string(),
            )
            .into());
        }
        let mut returns = Vec::with_capacity(bars.len() - 1);
        let mut timestamps = Vec::with_capacity(bars.len() - 1);
        for w in bars.windows(2) {
            let p0 = w[0].close.to_f64();
            let p1 = w[1].close.to_f64();
            if p0 <= 0.0 || p1 <= 0.0 {
                return Err(CalibrationError::InvalidData(
                    "Non-positive close price in Bar".to_string(),
                )
                .into());
            }
            returns.push((p1 / p0).ln());
            timestamps.push(w[1].timestamp.timestamp_millis());
        }
        Ok(CalibrationData::Univariate {
            values: returns,
            timestamps_ms: Some(timestamps),
            frequency: Some(bars[0].timeframe.name().to_string()),
            unit: Some("log_return".to_string()),
        })
    }
}

#[cfg(feature = "qallocation")]
pub mod qallocation_adapter {
    use crate::results::CalibrationResult;
    use std::collections::HashMap;

    /// Export calibrated parameters as metadata for `qallocation` risk/factor workflows.
    pub fn to_parameter_map(result: &CalibrationResult) -> HashMap<String, f64> {
        result
            .estimates
            .iter()
            .map(|e| (e.name.clone(), e.value))
            .collect()
    }
}

#[cfg(feature = "qexec")]
pub mod qexec_adapter {
    use crate::error::{CalibrationError, Result};
    use crate::problem::CalibrationData;

    /// Convert `qexec::types::EquityPoint` into log-returns for post-backtest model calibration.
    pub fn returns_from_equity(points: &[qexec::types::EquityPoint]) -> Result<CalibrationData> {
        if points.len() < 2 {
            return Err(CalibrationError::InvalidData(
                "Need >= 2 equity points".to_string(),
            )
            .into());
        }
        let mut returns = Vec::with_capacity(points.len() - 1);
        let mut ts = Vec::with_capacity(points.len() - 1);
        for w in points.windows(2) {
            if w[0].equity <= 0.0 || w[1].equity <= 0.0 {
                return Err(CalibrationError::InvalidData("Non-positive equity".into()).into());
            }
            returns.push((w[1].equity / w[0].equity).ln());
            ts.push(w[1].timestamp.timestamp_millis());
        }
        Ok(CalibrationData::Univariate {
            values: returns,
            timestamps_ms: Some(ts),
            frequency: None,
            unit: Some("log_return".to_string()),
        })
    }
}

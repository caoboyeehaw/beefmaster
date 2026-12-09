//! Plain-slice indicators. Every function sees only the slice it is given, so a
//! strategy that is handed bars up to `t` cannot read the future.

pub fn sma(x: &[f64], n: usize) -> Option<f64> {
    (n > 0 && x.len() >= n).then(|| x[x.len() - n..].iter().sum::<f64>() / n as f64)
}

/// Population stdev of the last `n` values.
pub fn stdev_pop(x: &[f64], n: usize) -> Option<f64> {
    let m = sma(x, n)?;
    let w = &x[x.len() - n..];
    Some((w.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n as f64).sqrt())
}

pub fn stdev_sample(x: &[f64]) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    let m = x.iter().sum::<f64>() / x.len() as f64;
    (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64).sqrt()
}

pub fn ema_series(x: &[f64], n: usize) -> Vec<f64> {
    let a = 2.0 / (n as f64 + 1.0);
    let mut out = Vec::with_capacity(x.len());
    for (k, &v) in x.iter().enumerate() {
        out.push(if k == 0 {
            v
        } else {
            a * v + (1.0 - a) * out[k - 1]
        });
    }
    out
}

/// Wilder RSI over the whole slice (seeded with the SMA of the first `n` changes).
pub fn rsi(c: &[f64], n: usize) -> Option<f64> {
    if n == 0 || c.len() <= n {
        return None;
    }
    let (mut gain, mut loss) = (0.0, 0.0);
    for k in 1..=n {
        let d = c[k] - c[k - 1];
        gain += d.max(0.0);
        loss += (-d).max(0.0);
    }
    let nf = n as f64;
    (gain, loss) = (gain / nf, loss / nf);
    for k in n + 1..c.len() {
        let d = c[k] - c[k - 1];
        gain = (gain * (nf - 1.0) + d.max(0.0)) / nf;
        loss = (loss * (nf - 1.0) + (-d).max(0.0)) / nf;
    }
    Some(if loss == 0.0 {
        100.0
    } else {
        100.0 - 100.0 / (1.0 + gain / loss)
    })
}

/// Wilder ATR over the whole slice.
pub fn atr(h: &[f64], l: &[f64], c: &[f64], n: usize) -> Option<f64> {
    if n == 0 || c.len() <= n {
        return None;
    }
    let tr = |k: usize| {
        (h[k] - l[k])
            .max((h[k] - c[k - 1]).abs())
            .max((l[k] - c[k - 1]).abs())
    };
    let nf = n as f64;
    let mut a = (1..=n).map(tr).sum::<f64>() / nf;
    for k in n + 1..c.len() {
        a = (a * (nf - 1.0) + tr(k)) / nf;
    }
    Some(a)
}

pub fn highest(x: &[f64], n: usize) -> Option<f64> {
    (n > 0 && x.len() >= n).then(|| {
        x[x.len() - n..]
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max)
    })
}

pub fn lowest(x: &[f64], n: usize) -> Option<f64> {
    (n > 0 && x.len() >= n).then(|| {
        x[x.len() - n..]
            .iter()
            .cloned()
            .fold(f64::INFINITY, f64::min)
    })
}

/// Simple one-bar returns.
pub fn returns(c: &[f64]) -> Vec<f64> {
    c.windows(2).map(|w| w[1] / w[0] - 1.0).collect()
}

/// Log one-bar returns.
pub fn log_returns(c: &[f64]) -> Vec<f64> {
    c.windows(2).map(|w| (w[1] / w[0]).ln()).collect()
}

/// Civil (year, month, day) of a day count since 1970-01-01 (Hinnant).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `(year*12 + month)` of a unix timestamp.
pub fn month_key(t: i64) -> i64 {
    let (y, m, _) = civil_from_days(t.div_euclid(86_400));
    y * 12 + i64::from(m)
}

/// Last close of each calendar month in the slice, oldest first. The final entry
/// is the (possibly partial) month of the last bar.
pub fn month_end_closes(t: &[i64], c: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut last = i64::MIN;
    for (ts, v) in t.iter().zip(c) {
        let k = month_key(*ts);
        if k == last {
            *out.last_mut().unwrap() = *v;
        } else {
            out.push(*v);
            last = k;
        }
    }
    out
}

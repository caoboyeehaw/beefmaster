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

// Round 18 entries of the generated rules (`strategies/generated.rs`). Each reads only the
// slice it is given.

/// Bollinger (2001) bands: the `n`-bar SMA (middle band) and the SMA plus `k` population
/// standard deviations of the last `n` values (upper band).
pub fn bollinger(x: &[f64], n: usize, k: f64) -> Option<(f64, f64)> {
    let m = sma(x, n)?;
    Some((m, m + k * stdev_pop(x, n)?))
}

/// Wilder (1978) directional movement over the whole slice: `(ADX, +DI, -DI)` after the last
/// bar. True range and the two directional movements are Wilder-smoothed over `n` bars (first
/// value their sum over the first `n` changes); the ADX is the mean of the first `n` DX values,
/// then Wilder-smoothed. Needs `2 n` bars.
pub fn adx(h: &[f64], l: &[f64], c: &[f64], n: usize) -> Option<(f64, f64, f64)> {
    let len = c.len().min(h.len()).min(l.len());
    if n == 0 || len < 2 * n {
        return None;
    }
    let nf = n as f64;
    let (mut tr, mut pdm, mut mdm) = (0.0, 0.0, 0.0);
    let (mut avg, mut pdi, mut mdi, mut dx_n) = (0.0, 0.0, 0.0, 0usize);
    for k in 1..len {
        let t = (h[k] - l[k])
            .max((h[k] - c[k - 1]).abs())
            .max((l[k] - c[k - 1]).abs());
        let (up, dn) = (h[k] - h[k - 1], l[k - 1] - l[k]);
        let p = if up > dn && up > 0.0 { up } else { 0.0 };
        let m = if dn > up && dn > 0.0 { dn } else { 0.0 };
        if k <= n {
            (tr, pdm, mdm) = (tr + t, pdm + p, mdm + m);
        } else {
            tr += t - tr / nf;
            pdm += p - pdm / nf;
            mdm += m - mdm / nf;
        }
        if k < n {
            continue;
        }
        (pdi, mdi) = if tr > 0.0 {
            (100.0 * pdm / tr, 100.0 * mdm / tr)
        } else {
            (0.0, 0.0)
        };
        let dx = if pdi + mdi > 0.0 {
            100.0 * (pdi - mdi).abs() / (pdi + mdi)
        } else {
            0.0
        };
        dx_n += 1;
        avg = if dx_n <= n {
            avg + (dx - avg) / dx_n as f64
        } else {
            (avg * (nf - 1.0) + dx) / nf
        };
    }
    Some((avg, pdi, mdi))
}

/// Chande (1995) Aroon over the last `n + 1` bars: `(up, down)`, up = 100 x (n - bars since
/// the highest high) / n and down the same for the lowest low (the latest bar of a tie).
pub fn aroon(h: &[f64], l: &[f64], n: usize) -> Option<(f64, f64)> {
    if n == 0 || h.len() <= n || l.len() <= n {
        return None;
    }
    let at = |x: &[f64], better: fn(f64, f64) -> bool| {
        let w = &x[x.len() - n - 1..];
        let mut pos = 0;
        for (k, v) in w.iter().enumerate() {
            if !better(w[pos], *v) {
                pos = k;
            }
        }
        100.0 * pos as f64 / n as f64
    };
    // `better(best, v)`: the best so far stays only when strictly better than `v`.
    Some((at(h, |b, v| b > v), at(l, |b, v| b < v)))
}

/// Midpoint of the highest high and lowest low of the last `n` bars.
fn midpoint(h: &[f64], l: &[f64], n: usize) -> Option<f64> {
    Some((highest(h, n)? + lowest(l, n)?) / 2.0)
}

/// Hosoda's (1969) Ichimoku: `(conversion, base, cloud top)` after the last bar. Conversion and
/// base lines are the `tenkan`- and `kijun`-bar midpoints; the cloud under the last bar is the
/// two leading spans as they were computed `kijun` bars earlier (span A the mean of that bar's
/// conversion and base lines, span B its `2 kijun`-bar midpoint), so it reads nothing newer
/// than that bar. Needs `3 kijun` bars.
pub fn ichimoku(h: &[f64], l: &[f64], tenkan: usize, kijun: usize) -> Option<(f64, f64, f64)> {
    let len = h.len().min(l.len());
    if kijun == 0 || len < 3 * kijun {
        return None;
    }
    let (hp, lp) = (&h[..len - kijun], &l[..len - kijun]);
    let a = (midpoint(hp, lp, tenkan)? + midpoint(hp, lp, kijun)?) / 2.0;
    let b = midpoint(hp, lp, 2 * kijun)?;
    Some((
        midpoint(&h[..len], &l[..len], tenkan)?,
        midpoint(&h[..len], &l[..len], kijun)?,
        a.max(b),
    ))
}

/// Heikin-Ashi candles (Valcu 2004) over the slice, `(open, close)` per bar: close the mean of
/// the bar's open, high, low and close; open the mean of the previous candle's open and close
/// (the first open is the bar's (open + close) / 2).
pub fn heikin_ashi(o: &[f64], h: &[f64], l: &[f64], c: &[f64]) -> Vec<(f64, f64)> {
    let n = o.len().min(h.len()).min(l.len()).min(c.len());
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(n);
    for k in 0..n {
        let close = (o[k] + h[k] + l[k] + c[k]) / 4.0;
        let open = match out.last() {
            Some((po, pc)) => (po + pc) / 2.0,
            None => (o[k] + c[k]) / 2.0,
        };
        out.push((open, close));
    }
    out
}

/// Raschke and Connors' (1995) 3/10 oscillator at the last bar: `(line, signal)`, line =
/// SMA(`fast`) - SMA(`slow`) and signal its `sig`-bar SMA.
pub fn oscillator(c: &[f64], fast: usize, slow: usize, sig: usize) -> Option<(f64, f64)> {
    if sig == 0 || c.len() + 1 < slow.max(fast) + sig {
        return None;
    }
    let at = |j: usize| -> Option<f64> {
        let x = &c[..c.len() - j];
        Some(sma(x, fast)? - sma(x, slow)?)
    };
    let mut sum = 0.0;
    for j in 0..sig {
        sum += at(j)?;
    }
    Some((at(0)?, sum / sig as f64))
}

/// Kaufman's (1995) adaptive moving average over the slice: `(previous, last)` value. Efficiency
/// ratio over `n` bars (net change over the sum of absolute changes, 0 when nothing moved),
/// smoothing constant (ER x (2/(fast+1) - 2/(slow+1)) + 2/(slow+1))^2, seeded at the `n`-th
/// close. Needs `n + 1` bars.
pub fn kama(c: &[f64], n: usize, fast: usize, slow: usize) -> Option<(f64, f64)> {
    if n == 0 || c.len() <= n {
        return None;
    }
    let (fsc, ssc) = (2.0 / (fast as f64 + 1.0), 2.0 / (slow as f64 + 1.0));
    let mut noise: f64 = (1..n).map(|k| (c[k] - c[k - 1]).abs()).sum();
    let (mut prev, mut last) = (c[n - 1], c[n - 1]);
    for k in n..c.len() {
        noise += (c[k] - c[k - 1]).abs();
        if k > n {
            noise -= (c[k - n] - c[k - n - 1]).abs();
        }
        let er = if noise > 0.0 {
            ((c[k] - c[k - n]).abs() / noise).min(1.0)
        } else {
            0.0
        };
        let sc = (er * (fsc - ssc) + ssc).powi(2);
        prev = last;
        last += sc * (c[k] - last);
    }
    Some((prev, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn bollinger_by_hand() {
        // Last 4 of [9, 2, 4, 4, 6]: mean 4, population sd sqrt((4+0+0+4)/4) = sqrt(2).
        let (m, u) = bollinger(&[9.0, 2.0, 4.0, 4.0, 6.0], 4, 2.0).unwrap();
        assert!(
            close(m, 4.0) && close(u, 4.0 + 2.0 * 2f64.sqrt()),
            "{m} {u}"
        );
        assert_eq!(bollinger(&[1.0, 2.0], 3, 2.0), None);
    }

    #[test]
    fn adx_by_hand() {
        // n = 2. Changes 1..4: TR 3, 2, 2, 4; +DM 2, 1, 0, 3; -DM 0, 0, 1, 0.
        // k=2: TR 5, +DM 3, -DM 0 -> +DI 60, -DI 0, DX 100.
        // k=3: TR 4.5, +DM 1.5, -DM 1 -> +DI 33.3, -DI 22.2, DX 20; ADX (100 + 20) / 2 = 60.
        // k=4: TR 6.25, +DM 3.75, -DM 0.5 -> +DI 60, -DI 8, DX 5200/68; ADX (60 + DX) / 2.
        let h = [10.0, 12.0, 13.0, 12.0, 15.0];
        let l = [8.0, 9.0, 11.0, 10.0, 12.0];
        let c = [9.0, 11.0, 12.0, 11.0, 14.0];
        let (a, p, m) = adx(&h, &l, &c, 2).unwrap();
        assert!(close(p, 60.0) && close(m, 8.0), "{p} {m}");
        assert!(close(a, (60.0 + 5200.0 / 68.0) / 2.0), "{a}");
        let (a3, p3, m3) = adx(&h[..4], &l[..4], &c[..4], 2).unwrap();
        assert!(close(a3, 60.0) && close(p3, 100.0 / 3.0) && close(m3, 200.0 / 9.0));
        assert_eq!(adx(&h[..3], &l[..3], &c[..3], 2), None);
    }

    #[test]
    fn aroon_by_hand() {
        // n = 4 over all 5 bars: highest high at position 1 (3 bars ago), lowest low at 3.
        let h = [5.0, 7.0, 6.0, 4.0, 3.0];
        let l = [4.0, 5.0, 3.0, 2.0, 2.5];
        assert_eq!(aroon(&h, &l, 4), Some((25.0, 75.0)));
        // A tie takes the latest bar; a new high today is 100.
        assert_eq!(
            aroon(&[1.0, 3.0, 3.0], &[1.0, 1.0, 2.0], 2),
            Some((100.0, 50.0))
        );
        assert_eq!(aroon(&h, &l, 5), None);
    }

    #[test]
    fn ichimoku_by_hand() {
        // tenkan 1, kijun 2: the cloud under bar 5 comes from bar 3 (h 10..13, l 8..11).
        // Span A (12 + 11.5) / 2 = 11.75, span B (13 + 8) / 2 = 10.5.
        let h = [10.0, 11.0, 12.0, 13.0, 14.0, 15.0];
        let l = [8.0, 9.0, 10.0, 11.0, 12.0, 13.0];
        assert_eq!(ichimoku(&h, &l, 1, 2), Some((14.0, 13.5, 11.75)));
        assert_eq!(ichimoku(&h[..5], &l[..5], 1, 2), None);
    }

    #[test]
    fn heikin_ashi_by_hand() {
        let ha = heikin_ashi(
            &[10.0, 11.0, 12.0],
            &[12.0, 13.0, 13.0],
            &[9.0, 10.0, 11.0],
            &[11.0, 12.0, 11.0],
        );
        assert_eq!(ha, [(10.5, 10.5), (10.5, 11.5), (11.0, 11.75)]);
    }

    #[test]
    fn oscillator_by_hand() {
        // fast 1, slow 2, signal 2 on [1, 2, 4, 7]: lines 4 - 3 = 1 and 7 - 5.5 = 1.5.
        assert_eq!(
            oscillator(&[1.0, 2.0, 4.0, 7.0], 1, 2, 2),
            Some((1.5, 1.25))
        );
        assert_eq!(oscillator(&[1.0, 2.0], 1, 2, 2), None);
    }

    #[test]
    fn kama_by_hand() {
        // n 2, fast 1 (constant 1), slow 3 (constant 0.5) on [1, 2, 3, 2]: seed 2; bar 2 ER 1,
        // constant 1, KAMA 3; bar 3 ER 0, constant 0.25, KAMA 3 + 0.25 x (2 - 3) = 2.75.
        assert_eq!(kama(&[1.0, 2.0, 3.0, 2.0], 2, 1, 3), Some((3.0, 2.75)));
        assert_eq!(kama(&[1.0, 2.0], 2, 1, 3), None);
    }
}

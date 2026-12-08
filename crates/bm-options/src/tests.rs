use super::*;

fn inp(
    spot: f64,
    strike: f64,
    t: f64,
    r: f64,
    q: f64,
    vol: f64,
    right: OptionRight,
) -> PricingInput {
    PricingInput {
        spot,
        strike,
        t_years: t,
        rate: r,
        div_yield: q,
        vol,
        right,
        style: Style::European,
    }
}

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(
        (a - b).abs() <= tol,
        "{what}: got {a}, want {b} (tol {tol})"
    );
}

/// Published reference values (Hull, Options, Futures and Other Derivatives).
#[test]
fn reference_values() {
    // Hull Ex. 15.6: S=42 K=40 r=10% vol=20% T=0.5 -> call 4.76, put 0.81.
    let c = price(&inp(42.0, 40.0, 0.5, 0.10, 0.0, 0.20, OptionRight::Call));
    let p = price(&inp(42.0, 40.0, 0.5, 0.10, 0.0, 0.20, OptionRight::Put));
    near(c.price, 4.76, 1e-2, "hull call");
    near(p.price, 0.81, 1e-2, "hull put");

    // Hull Ch. 19: S=49 K=50 r=5% vol=20% T=20 weeks, no dividends.
    let t = 20.0 / 52.0;
    let c = price(&inp(49.0, 50.0, t, 0.05, 0.0, 0.20, OptionRight::Call));
    near(c.price, 2.40, 1e-2, "ch19 call");
    near(c.delta, 0.522, 1e-3, "ch19 delta");
    near(c.gamma, 0.066, 1e-3, "ch19 gamma");
    near(c.theta * 365.0, -4.31, 1e-2, "ch19 theta/yr");
    near(c.vega * 100.0, 12.1, 1e-1, "ch19 vega");
    near(c.rho * 100.0, 8.91, 1e-2, "ch19 rho");

    // Hull Ex. 17.?: index S=930 K=900 r=8% q=3% vol=20% T=2 months -> call 51.83.
    let c = price(&inp(
        930.0,
        900.0,
        2.0 / 12.0,
        0.08,
        0.03,
        0.20,
        OptionRight::Call,
    ));
    near(c.price, 51.83, 1e-2, "index call");

    // Hull Fig. 21.x: American put S=K=50 r=10% vol=40% T=5 months -> 4.28
    // (European 4.08).
    let eu = inp(50.0, 50.0, 5.0 / 12.0, 0.10, 0.0, 0.40, OptionRight::Put);
    near(price(&eu).price, 4.08, 1e-2, "euro put");
    let am = price(&PricingInput {
        style: Style::American,
        ..eu
    });
    near(am.price, 4.28, 2e-2, "american put");
}

#[test]
fn norm_cdf_known() {
    near(norm_cdf(0.0), 0.5, 1e-12, "N(0)");
    near(norm_cdf(1.0), 0.841_344_746_068_543, 1e-12, "N(1)");
    near(norm_cdf(-1.96), 0.024_997_895_148_220_4, 1e-12, "N(-1.96)");
}

#[test]
fn put_call_parity_with_dividends() {
    let (s, k, t, r, q, v) = (100.0, 95.0, 0.75, 0.04, 0.02, 0.3);
    let c = price(&inp(s, k, t, r, q, v, OptionRight::Call)).price;
    let p = price(&inp(s, k, t, r, q, v, OptionRight::Put)).price;
    near(
        c - p,
        s * (-q * t).exp() - k * (-r * t).exp(),
        1e-10,
        "parity",
    );
}

#[test]
fn greeks_match_finite_differences() {
    let base = inp(100.0, 105.0, 0.5, 0.03, 0.01, 0.25, OptionRight::Put);
    let g = price(&base);
    let f = |i: PricingInput| price(&i).price;
    let h = 0.01;
    let d = (f(PricingInput {
        spot: 100.0 + h,
        ..base
    }) - f(PricingInput {
        spot: 100.0 - h,
        ..base
    })) / (2.0 * h);
    near(g.delta, d, 1e-6, "delta");
    let v = f(PricingInput { vol: 0.255, ..base }) - f(PricingInput { vol: 0.245, ..base });
    near(g.vega, v, 1e-4, "vega");
    let th = f(PricingInput {
        t_years: 0.5 - 1.0 / 365.0,
        ..base
    }) - g.price;
    near(g.theta, th, 2e-3, "theta");
    let rho = f(PricingInput {
        rate: 0.035,
        ..base
    }) - f(PricingInput {
        rate: 0.025,
        ..base
    });
    near(g.rho, rho, 1e-4, "rho");
}

#[test]
fn american_bounds() {
    let put = PricingInput {
        style: Style::American,
        ..inp(90.0, 100.0, 1.0, 0.06, 0.0, 0.25, OptionRight::Put)
    };
    let eu_put = price(&PricingInput {
        style: Style::European,
        ..put
    })
    .price;
    let am = price(&put);
    assert!(am.price > eu_put && am.price >= 10.0);
    assert!(am.delta < 0.0 && am.gamma > 0.0, "{am:?}");
    // No dividends: American call == European call.
    let call = inp(100.0, 100.0, 1.0, 0.05, 0.0, 0.2, OptionRight::Call);
    near(
        price(&PricingInput {
            style: Style::American,
            ..call
        })
        .price,
        price(&call).price,
        1e-12,
        "american call",
    );
    // Dividend-paying American call is worth at least the European one.
    let divcall = PricingInput {
        div_yield: 0.06,
        ..call
    };
    assert!(
        price(&PricingInput {
            style: Style::American,
            ..divcall
        })
        .price
            >= price(&divcall).price - 1e-3
    );
}

#[test]
fn implied_vol_round_trip() {
    for &(k, right, style) in &[
        (90.0, OptionRight::Call, Style::European),
        (110.0, OptionRight::Put, Style::European),
        (100.0, OptionRight::Call, Style::European),
        (105.0, OptionRight::Put, Style::American),
    ] {
        let i = PricingInput {
            style,
            ..inp(100.0, k, 0.4, 0.03, 0.01, 0.37, right)
        };
        let target = price(&i).price;
        let iv = implied_vol(target, &PricingInput { vol: 0.1, ..i }).expect("iv");
        near(iv, 0.37, 1e-5, "iv");
    }
    let i = inp(100.0, 100.0, 0.5, 0.03, 0.0, 0.2, OptionRight::Call);
    assert_eq!(implied_vol(0.0, &i), None);
    assert_eq!(implied_vol(1000.0, &i), None); // above spot: impossible
}

#[test]
fn expiry_and_zero_vol_are_intrinsic() {
    let g = price(&inp(110.0, 100.0, 0.0, 0.05, 0.0, 0.2, OptionRight::Call));
    assert_eq!((g.price, g.delta), (10.0, 1.0));
    let g = price(&inp(110.0, 100.0, 0.5, 0.0, 0.0, 0.0, OptionRight::Put));
    assert_eq!((g.price, g.delta), (0.0, 0.0));
}

fn opt(right: OptionRight, strike: f64, qty: f64, premium: f64) -> Leg {
    Leg {
        right: Some(right),
        strike,
        expiry_days: 30.0,
        qty,
        premium,
        vol: 0.25,
    }
}

#[test]
fn long_call_profile() {
    let legs = [opt(OptionRight::Call, 100.0, 1.0, 3.0)];
    let rp = risk_profile(&legs, 100.0, 0.03, 0.0, 10.0);
    assert_eq!(rp.max_profit, None);
    near(rp.max_loss.unwrap(), -300.0, 1e-6, "max loss");
    assert_eq!(rp.breakevens.len(), 1);
    near(rp.breakevens[0], 103.0, 1e-6, "breakeven");
    assert!(rp.pop > 0.2 && rp.pop < 0.5, "pop {}", rp.pop);
    assert_eq!(rp.spots.len(), rp.pl_expiry.len());
    assert_eq!(rp.spots.len(), rp.pl_today.len());
    assert!(rp.net_greeks.delta > 30.0 && rp.net_greeks.delta < 70.0);
    // Time value: today's P&L above expiry P&L at the money.
    let mid = rp.spots.iter().position(|&s| s >= 100.0).unwrap();
    assert!(rp.pl_today[mid] > rp.pl_expiry[mid]);
}

#[test]
fn iron_condor_profile() {
    // Short 95/90 put spread, short 105/110 call spread, $1.50 credit each side.
    let legs = [
        opt(OptionRight::Put, 90.0, 1.0, 0.5),
        opt(OptionRight::Put, 95.0, -1.0, 2.0),
        opt(OptionRight::Call, 105.0, -1.0, 2.0),
        opt(OptionRight::Call, 110.0, 1.0, 0.5),
    ];
    let rp = risk_profile(&legs, 100.0, 0.03, 0.0, 0.0);
    near(rp.max_profit.unwrap(), 300.0, 1e-6, "max profit");
    near(rp.max_loss.unwrap(), -200.0, 1e-6, "max loss");
    assert_eq!(rp.breakevens.len(), 2);
    near(rp.breakevens[0], 92.0, 1e-6, "lower be");
    near(rp.breakevens[1], 108.0, 1e-6, "upper be");
    assert!(rp.pop > 0.5 && rp.pop < 0.95, "pop {}", rp.pop);
}

#[test]
fn unbounded_loss_and_stock_legs() {
    // Covered call: long 100 shares at 100, short one 105 call for 2.
    let legs = [
        Leg {
            right: None,
            strike: 0.0,
            expiry_days: 0.0,
            qty: 100.0,
            premium: 100.0,
            vol: 0.0,
        },
        opt(OptionRight::Call, 105.0, -1.0, 2.0),
    ];
    let rp = risk_profile(&legs, 100.0, 0.03, 0.0, 0.0);
    near(rp.max_profit.unwrap(), 700.0, 1e-6, "max profit");
    near(rp.max_loss.unwrap(), -9800.0, 1e-6, "max loss at S=0");
    near(rp.breakevens[0], 98.0, 1e-6, "breakeven");
    // Naked short call: loss unbounded.
    let rp = risk_profile(
        &[opt(OptionRight::Call, 100.0, -1.0, 3.0)],
        100.0,
        0.03,
        0.0,
        0.0,
    );
    assert_eq!(rp.max_loss, None);
    near(rp.max_profit.unwrap(), 300.0, 1e-6, "short call profit");
    // Short stock: loss unbounded, profit capped at the entry price.
    let short = Leg {
        right: None,
        strike: 0.0,
        expiry_days: 0.0,
        qty: -10.0,
        premium: 50.0,
        vol: 0.0,
    };
    let rp = risk_profile(&[short], 50.0, 0.03, 0.0, 0.0);
    assert_eq!(rp.max_loss, None);
    near(rp.max_profit.unwrap(), 500.0, 1e-6, "short stock profit");
}

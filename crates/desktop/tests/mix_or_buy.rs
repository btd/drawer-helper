mod common;

use common::{core::store_in, *};
use gpui_kit::TestAppContext;
use paint_core::{
    advice::{Target, TargetResult, Wanted, answer},
    catalogue::ResolvedPaint,
    mixer::KubelkaMunk,
    solver::Verdict,
};

/// A paint that is not owned with this verdict, and what the agent would say about it.
fn with_verdict(paints: &[ResolvedPaint], verdict: Verdict) -> (ResolvedPaint, TargetResult) {
    let others = paints
        .iter()
        .filter(|p| !p.owned && p.mixable && p.lab().is_some());
    let targets = others.map(|p| Target::new(p.name.clone(), Wanted::Paint(p.clone())));
    let report = answer(&KubelkaMunk, paints, targets.take(200).collect());
    let mut results = report.results.into_iter();
    let found = results.find(|r| r.verdict == Some(verdict)).unwrap();
    let Wanted::Paint(paint) = found.target.wanted.clone() else {
        unreachable!()
    };
    (paint, found)
}

fn open_paint(cx: &mut TestAppContext, screen: &Screen, paint: &ResolvedPaint) {
    screen.input(cx, &format!("{} {}", paint.vendor, paint.code));
    screen.click(cx, &format!("paint-{}-{}", paint.vendor, paint.code));
}

#[gpui_kit::test]
fn answers_as_the_agent_does(cx: &mut TestAppContext) {
    let knight = knight();
    let paints = store_in(&data(&knight)).paints().unwrap();
    let screen = shelf(cx, &data(&knight));
    for (verdict, text) in [
        (
            Verdict::Close,
            "Buying is not needed. This mix comes close.",
        ),
        (
            Verdict::Near,
            "This mix is usable. Buying it gives a closer colour.",
        ),
        (
            Verdict::OutOfReach,
            "Buying makes more sense. This is as close as your paints get:",
        ),
    ] {
        let (paint, result) = with_verdict(&paints, verdict);
        open_paint(cx, &screen, &paint);
        screen.wait_for(cx, text);
        assert!(screen.mentions(cx, "Compared with this paint: "));
        let labels = screen.labels(cx);
        let mix = labels.iter().position(|l| l == text).unwrap();
        for part in result.recommended.unwrap().ingredients {
            let own = labels[mix..].contains(&part.paint.code);
            assert!(own, "{} not in {:#?}", part.paint.code, &labels[mix..]);
        }
        screen.press(cx, "escape");
        screen.press(cx, FIND);
        screen.press(cx, "escape");
    }
}

#[gpui_kit::test]
fn a_metallic_has_no_mix(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = shelf(cx, &data(&knight));
    let paints = store_in(&data(&knight)).paints().unwrap();
    let metallic = paints.iter().find(|p| !p.mixable && !p.owned).unwrap();
    open_paint(cx, &screen, metallic);
    screen.sees(cx, &["Paints of this kind cannot be mixed from others."]);
    screen.sees_not(cx, &["Mix it or buy it?"]);
}

#[gpui_kit::test]
fn an_empty_shelf_and_an_owned_paint_have_no_mix(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.input(cx, "vallejo 72.021");
    screen.click(cx, "paint-Vallejo-72.021");
    screen.wait_for(cx, "You have no paints to mix it from.");
    screen.click(cx, "add");
    screen.wait_until(cx, "adding", |s, cx| s.mentions(cx, "is on your shelf."));
    screen.sees_not(cx, &["Mix it or buy it?"]);
}

#[gpui_kit::test]
fn the_answer_follows_the_shelf(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let screen = shelf(cx, dir.path());
    screen.input(cx, "vallejo 72.021");
    screen.click(cx, "paint-Vallejo-72.021");
    screen.wait_for(cx, "You have no paints to mix it from.");
    let paint = paint_core::catalogue::PaintRef {
        code: Some("72.022".into()),
        ..Default::default()
    };
    let new = paint_core::shelf::NewPaint {
        paint,
        ..Default::default()
    };
    store_in(dir.path()).add(vec![new]).unwrap();
    screen.wait_until(cx, "a mix", |s, cx| {
        s.mentions(cx, "Compared with this paint: ")
    });
}

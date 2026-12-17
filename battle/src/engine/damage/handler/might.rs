use crate::engine::entity::attr::AttrId;

pub(super) fn resolve(
    is_ultimate: bool,
    is_conduit: bool,
    attribute: impl Fn(AttrId) -> i32,
) -> (i32, i32) {
    let conduit = if is_conduit {
        attribute(AttrId::ConduitMight)
    } else {
        0
    };
    let ultimate = attribute(AttrId::UltimateMight);
    let incantation = attribute(AttrId::IncantationMight);

    if is_ultimate {
        let converted = incantation * attribute(AttrId::UltimateIncantationMightMultiplier) / 1000;
        let rate = 1000_i64 + i64::from(attribute(AttrId::UltimateMightMultiplier));
        let precise = (1000_i64 + i64::from(conduit) + i64::from(converted)) * 1000
            + i64::from(ultimate) * rate;
        let precise = precise.clamp(i64::from(i32::MIN) * 1000, i64::from(i32::MAX) * 1000);
        (
            precise.div_euclid(1000) as i32,
            precise.rem_euclid(1000) as i32,
        )
    } else {
        // Attribute 224 (术法威力系数) scales the incantation might the way 221 scales the
        // ultimate might, sign included. Official capture of 2026-12-14 (1554): 梁月's 驱厉
        // (+0.4% per layer) and 8 傩舞 (+40%) on 术法威力 +10%/-5% give 4710, 22746 and 66118
        // exactly; adding 224 to the might instead overshoots by up to 6%.
        let converted = ultimate * attribute(AttrId::IncantationSkillUltMightMultiplier) / 1000;
        let rate = 1000_i64 + i64::from(attribute(AttrId::IncantationMightMultiplier));
        let precise = (1000_i64 + i64::from(conduit) + i64::from(converted)) * 1000
            + i64::from(incantation) * rate;
        let precise = precise.clamp(i64::from(i32::MIN) * 1000, i64::from(i32::MAX) * 1000);
        (
            precise.div_euclid(1000) as i32,
            precise.rem_euclid(1000) as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributes(pairs: &'static [(AttrId, i32)]) -> impl Fn(AttrId) -> i32 {
        move |attr| {
            pairs
                .iter()
                .find_map(|(id, value)| (*id == attr).then_some(*value))
                .unwrap_or_default()
        }
    }

    #[test]
    fn the_incantation_coefficient_scales_incantation_might() {
        // 术法威力 +10% with 17 layers of 驱厉 (+6.8%): 1106.8 (official 1554 round 7: 4710).
        let attrs = attributes(&[
            (AttrId::IncantationMight, 100),
            (AttrId::IncantationMightMultiplier, 68),
        ]);
        assert_eq!(resolve(false, false, attrs), (1106, 800));
        // A negative 术法威力 is scaled too (round 9: -5% with 23 layers, 945.4).
        let attrs = attributes(&[
            (AttrId::IncantationMight, -50),
            (AttrId::IncantationMightMultiplier, 92),
        ]);
        assert_eq!(resolve(false, false, attrs), (945, 400));
        // Without a coefficient nothing changes, and an ultimate ignores it.
        assert_eq!(
            resolve(false, false, attributes(&[(AttrId::IncantationMight, 100)])),
            (1100, 0)
        );
        let attrs = attributes(&[
            (AttrId::UltimateMight, 300),
            (AttrId::IncantationMightMultiplier, 500),
        ]);
        assert_eq!(resolve(true, false, attrs), (1300, 0));
    }
}

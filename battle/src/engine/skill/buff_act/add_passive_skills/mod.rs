/// `865#<skill>` or `865#<skill>,<skill>,…`: the passive skills a buff adds to its holder.
/// 14-4's 场地主控 119401200 adds three at once (`865#119401203,119401205,119401207`).
pub fn parse(raw_args: &[String]) -> Option<Vec<i32>> {
    let [raw] = raw_args else {
        return None;
    };
    raw.split(',')
        .map(|part| part.trim().parse::<i32>().ok().filter(|skill_id| *skill_id > 0))
        .collect::<Option<Vec<_>>>()
        .filter(|skill_ids| !skill_ids.is_empty())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_one_or_several_passive_skills() {
        assert_eq!(parse(&["30290141".to_owned()]), Some(vec![30290141]));
        assert_eq!(
            parse(&["119401203,119401205,119401207".to_owned()]),
            Some(vec![119401203, 119401205, 119401207])
        );
        assert_eq!(parse(&["1,x".to_owned()]), None);
        assert_eq!(parse(&[]), None);
    }
}

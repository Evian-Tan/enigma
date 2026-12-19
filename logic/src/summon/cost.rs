use super::*;

enum SummonConstId {
    SinglePullCurrencyCost = 70,
}

pub(super) struct Payment {
    pub cost: reward::RewardSet,
    pub discount: Option<i32>,
}

pub(super) async fn quote(
    db: &SqlitePool,
    player_id: i64,
    pool: &config::summon_pool::SummonPool,
    count: i32,
) -> Result<Payment, AppError> {
    let cost = if count == 10 {
        &pool.cost10
    } else {
        &pool.cost1
    };
    let mut remaining = 0;
    let mut discount = None;
    if count == 10
        && pool.discount_time10 > 0
        && let Some(price) = single_item_discount(&pool.discount_cost10)
        && let Some(window) = scheduled_pools()
            .into_iter()
            .find(|window| window.pool_id == pool.id)
    {
        remaining = summon::sync_summon_pool(db, player_id, window).await?;
        discount = (remaining > 0).then_some(price);
    }
    if count == 10
        && discount.is_none()
        && let Some(cost) = mixed_ten_pull_cost(db, player_id, &pool.cost10, &pool.cost1).await?
    {
        return Ok(Payment {
            cost,
            discount: None,
        });
    }
    let (cost, used_discount) = select_summon_cost(db, player_id, cost, discount).await?;
    Ok(Payment {
        cost,
        discount: used_discount.then_some(remaining),
    })
}

/// A ten-pull with no ten-pull ticket spends single-pull tickets in the pool's single-cost order
/// and pays every pull still missing with the single-pull currency (const 70, 180 crystals).
/// Official 4.0 capture 1046, pool 40161 (`cost1` 独一调·不渝者的领航 | 独一律): one ten-pull
/// used up 独一调 and topped up with 独一律 (#470), the next spent the last 7 独一律 and
/// 3 × 180 crystals (#488). Whole ten-pull tickets (`1#140137#1`, `1#140002#1`) go first.
async fn mixed_ten_pull_cost(
    db: &SqlitePool,
    player_id: i64,
    cost10: &str,
    cost1: &str,
) -> Result<Option<reward::RewardSet>, AppError> {
    for option in cost10.split('|') {
        let option = reward::parse(option);
        let whole_ticket = option.currencies.is_empty()
            && matches!(option.items.as_slice(), [(_, 1)]);
        if whole_ticket && can_pay(db, player_id, &option).await? {
            return Ok(Some(option));
        }
    }
    let mut singles = Vec::new();
    for option in cost1.split('|') {
        let option = reward::parse(option);
        match (option.items.as_slice(), option.currencies.is_empty()) {
            ([(item_id, 1)], true) => singles.push(*item_id),
            _ => return Ok(None),
        }
    }
    if singles.is_empty() {
        return Ok(None);
    }
    let items = UserItemModel::new(player_id, db.clone());
    let mut missing = 10;
    let mut cost = reward::RewardSet::default();
    for item_id in singles {
        if missing == 0 {
            break;
        }
        let owned = items
            .get_item(item_id)
            .await?
            .map(|item| item.quantity)
            .unwrap_or_default()
            .max(0);
        let used = owned.min(missing);
        if used > 0 {
            cost.items.push((item_id, used));
            missing -= used;
        }
    }
    if missing > 0 {
        let Some((currency_id, per_pull)) = config::configs::get()
            .r#const
            .get(SummonConstId::SinglePullCurrencyCost as i32)
            .map(|row| reward::parse(&row.value))
            .and_then(|cost| cost.currencies.into_iter().next())
            .filter(|(_, amount)| *amount > 0)
        else {
            return Ok(None);
        };
        cost.currencies
            .push((currency_id, per_pull.saturating_mul(missing)));
    }
    if can_pay(db, player_id, &cost).await? {
        Ok(Some(cost))
    } else {
        Err(AppError::InsufficientCurrency)
    }
}

fn single_item_discount(value: &str) -> Option<(u32, i32)> {
    if value.contains('|') {
        return None;
    }
    match reward::parse(value).items.as_slice() {
        [price] if price.1 > 0 => Some(*price),
        _ => None,
    }
}

pub(super) async fn select_summon_cost(
    db: &SqlitePool,
    player_id: i64,
    cost: &str,
    discount: Option<(u32, i32)>,
) -> Result<(reward::RewardSet, bool), AppError> {
    let mut fallback = None;
    for option in cost.split('|') {
        let mut option = reward::parse(option);
        let mut discounted = false;
        if let Some((item, reduced)) = discount
            && let [(id, amount)] = option.items.as_mut_slice()
            && *id == item
            && reduced < *amount
        {
            *amount = reduced;
            discounted = true;
        }
        if can_pay(db, player_id, &option).await? {
            return Ok((option, discounted));
        }
        fallback = Some((option, discounted));
    }

    let (mut fallback, discounted) = fallback.ok_or(AppError::InvalidRequest)?;
    if fallback.items.len() != 1 || !fallback.currencies.is_empty() {
        return Err(AppError::InsufficientCurrency);
    }
    let (item_id, required) = fallback.items[0];
    let owned = UserItemModel::new(player_id, db.clone())
        .get_item(item_id)
        .await?
        .map(|item| item.quantity)
        .unwrap_or_default()
        .clamp(0, required);
    let missing = required.saturating_sub(owned);
    let currency_cost = config::configs::get()
        .r#const
        .get(SummonConstId::SinglePullCurrencyCost as i32)
        .map(|row| reward::parse(&row.value))
        .and_then(|cost| cost.currencies.into_iter().next())
        .filter(|(_, amount)| *amount > 0)
        .ok_or(AppError::InvalidRequest)?;
    fallback.items = (owned > 0)
        .then_some((item_id, owned))
        .into_iter()
        .collect();
    fallback
        .currencies
        .push((currency_cost.0, currency_cost.1.saturating_mul(missing)));
    if can_pay(db, player_id, &fallback).await? {
        return Ok((fallback, discounted));
    }

    Err(AppError::InsufficientCurrency)
}

async fn can_pay(
    db: &SqlitePool,
    player_id: i64,
    rewards: &reward::RewardSet,
) -> Result<bool, AppError> {
    let items = UserItemModel::new(player_id, db.clone());
    for (item_id, amount) in &rewards.items {
        let current = items
            .get_item(*item_id)
            .await?
            .map(|item| item.quantity)
            .unwrap_or_default();
        if current < *amount {
            return Ok(false);
        }
    }

    let currencies = UserCurrencyModel::new(player_id, db.clone());
    for (currency_id, amount) in &rewards.currencies {
        let current = currencies
            .get_currency(*currency_id)
            .await?
            .map(|currency| currency.quantity)
            .unwrap_or_default();
        if current < *amount {
            return Ok(false);
        }
    }

    Ok(!rewards.items.is_empty() || !rewards.currencies.is_empty())
}

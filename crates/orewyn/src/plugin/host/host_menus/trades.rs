//! `open-trades` and `open-trades-on`: read the offers of a trade screen.

use super::failed;
use crate::kernel::{ClientOp, Worlds};
use crate::model::item::{ItemData, ItemStack, Offer};
use crate::model::{MenuId, TradeMenu, Trader};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_entities::any::uuid;
use crate::plugin::host::host_items;

/// The most offers of one screen.
const MAX_OFFERS: usize = 64;
/// The bytes of one offer beside its items.
const NUMBERS: usize = 24;
/// The highest level of a trader.
const MAX_LEVEL: u8 = 5;

/// The change that `open-trades` and `open-trades-on` ask for.
pub(super) fn op(
    worlds: &Worlds,
    plugin: &str,
    arguments: &[Value],
) -> Result<ClientOp, ContractError> {
    let [
        Value::U32(number),
        mob,
        Value::Bytes(title),
        Value::Bytes(items),
        Value::Bytes(numbers),
        Value::U8(level),
        Value::U32(xp),
    ] = arguments
    else {
        return Err(bad_call());
    };
    let mob = match mob {
        Value::U32(number) => Trader::Own(*number),
        Value::Str(name) => Trader::Any(uuid(name)?),
        _ => return Err(bad_call()),
    };
    let (level, xp) = (*level, *xp);
    if level > MAX_LEVEL {
        return Err(failed(format!("a level is 0 to {MAX_LEVEL}, not {level}")));
    }
    let data = worlds.item_data().map_err(failed)?;
    Ok(ClientOp::Trades(Box::new(TradeMenu {
        id: MenuId {
            plugin: plugin.to_owned(),
            number: *number,
        },
        mob,
        title: host_items::text(&data.table, title)?,
        offers: offers(&data, items, numbers)?,
        level: level.into(),
        xp: i32::try_from(xp).unwrap_or(i32::MAX),
    })))
}

fn bad_call() -> ContractError {
    ContractError::BadCall("open-trades: the arguments do not match the contract".into())
}

fn offers(data: &ItemData, items: &[u8], numbers: &[u8]) -> Result<Vec<Offer>, ContractError> {
    let mut stacks = host_items::read(data, items, None)?.into_iter();
    let (numbers, rest) = numbers.as_chunks::<NUMBERS>();
    let count = numbers.len();
    if !(1..=MAX_OFFERS).contains(&count) || !rest.is_empty() || stacks.len() != count * 3 {
        return Err(failed(format!(
            "a trade screen has 1 to {MAX_OFFERS} offers of 3 items and {NUMBERS} bytes each"
        )));
    }
    let mut next = || stacks.next().and_then(|(_, stack)| stack);
    numbers
        .iter()
        .map(|bytes| {
            let [cost, cost_b, result] = [next(), next(), next()];
            offer(cost, cost_b, result, bytes)
        })
        .collect()
}

fn offer(
    cost: Option<ItemStack>,
    cost_b: Option<ItemStack>,
    result: Option<ItemStack>,
    bytes: &[u8; NUMBERS],
) -> Result<Offer, ContractError> {
    let (words, _) = bytes.as_chunks::<4>();
    let &[uses, max_uses, xp, demand, special_price, multiplier] = words else {
        return Err(failed("an offer is cut short"));
    };
    let count = |w| i32::try_from(u32::from_le_bytes(w)).unwrap_or(i32::MAX);
    let price_multiplier = f32::from_le_bytes(multiplier);
    let (Some(cost), Some(result)) = (cost, result) else {
        return Err(failed("an offer has a first cost and a result"));
    };
    if !price_multiplier.is_finite() {
        return Err(failed("a price multiplier is a finite number"));
    }
    Ok(Offer {
        cost,
        cost_b,
        result,
        uses: count(uses),
        max_uses: count(max_uses),
        // The plugin hears the trade and gives what it is worth.
        reward_exp: false,
        xp: count(xp),
        special_price: i32::from_le_bytes(special_price),
        price_multiplier,
        demand: i32::from_le_bytes(demand),
    })
}

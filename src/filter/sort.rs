//! Adaptive output ordering from bundled permutations and the inverse ranks derived from them.
//!
//! The twelve language-independent orders live in the index; the thirteen label-ordered ones
//! live in a language section. Both use [`StoredOrder`] and the same selection strategy.

use super::{
    SortField,
    bitmap::Bitmap,
    sort_compare::{SortKeys, compare},
};
use crate::AppError;
use crate::lang_pack::{LABEL_SORT_FIELDS, LANGUAGE_INDEPENDENT_SORT_FIELDS, StoredOrder};
use crate::model::{Dataset, LocationId};

/// Inverse permutations of one [`StoredOrder`], indexed by location ID.
///
/// Bundles store only the permutations. Inverting one is the same pass that proves it is a
/// permutation, so a stored inverse would add bytes that loading has to walk anyway.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OrderRanks {
    ascending: Vec<u32>,
    descending: Vec<u32>,
}

impl OrderRanks {
    /// Inverts both directions of an order this process sorted itself.
    fn of_built(order: &StoredOrder) -> Self {
        Self {
            ascending: inverse(&order.ascending),
            descending: inverse(&order.descending),
        }
    }

    /// Inverts both directions of an order read from a bundle, rejecting any direction that
    /// is not a permutation of `0..count`.
    fn checked(order: &StoredOrder, count: usize) -> Result<Self, AppError> {
        Ok(Self {
            ascending: checked_inverse(&order.ascending, count)?,
            descending: checked_inverse(&order.descending, count)?,
        })
    }
}

/// One column's stored permutations together with their derived ranks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ColumnOrder<'a> {
    /// Both directions as stored.
    pub(crate) stored: &'a StoredOrder,
    /// Inverse of both directions.
    pub(crate) ranks: &'a OrderRanks,
}

/// Orders for `LANGUAGE_INDEPENDENT_SORT_FIELDS`, stored in that order so lookup is positional.
pub(super) struct SortOrders {
    orders: Vec<StoredOrder>,
    ranks: Vec<OrderRanks>,
}

impl SortOrders {
    /// Order for a language-independent column; `None` for label-ordered columns.
    pub(super) fn get(&self, field: SortField) -> Option<ColumnOrder<'_>> {
        find(
            &LANGUAGE_INDEPENDENT_SORT_FIELDS,
            &self.orders,
            &self.ranks,
            field,
        )
    }

    /// Pairs stored orders with the ranks derived for them, in the same positions.
    pub(super) fn from_stored(orders: Vec<StoredOrder>, ranks: Vec<OrderRanks>) -> Self {
        Self { orders, ranks }
    }
}

/// Sorts every language-independent column offline, in `LANGUAGE_INDEPENDENT_SORT_FIELDS` order.
pub(super) fn independent_orders(dataset: &Dataset) -> Vec<StoredOrder> {
    let keys = SortKeys::identifiers(dataset);
    build_orders(dataset, &keys, &LANGUAGE_INDEPENDENT_SORT_FIELDS)
}

/// Sorts the thirteen label-ordered columns of one language, in `LABEL_SORT_FIELDS` order.
pub(super) fn label_orders(dataset: &Dataset, keys: &SortKeys) -> Vec<StoredOrder> {
    build_orders(dataset, keys, &LABEL_SORT_FIELDS)
}

/// Ranks for orders this process built, in the same positions.
pub(super) fn built_ranks(orders: &[StoredOrder]) -> Vec<OrderRanks> {
    orders.iter().map(OrderRanks::of_built).collect()
}

/// Checks that stored `orders` name exactly `fields` in order and that every direction is a
/// permutation of `0..count`, and returns their ranks in the same positions.
pub(super) fn checked_ranks(
    fields: &[SortField],
    orders: &[StoredOrder],
    count: usize,
) -> Result<Vec<OrderRanks>, AppError> {
    if orders.len() != fields.len()
        || orders
            .iter()
            .zip(fields)
            .any(|(order, field)| order.field != *field)
    {
        return Err(AppError::InvalidData(
            "sort orders are missing, duplicated, or out of order".to_owned(),
        ));
    }
    orders
        .iter()
        .map(|order| OrderRanks::checked(order, count))
        .collect()
}

/// Finds a column's order by its position in `fields`, without searching or allocating.
pub(super) fn find<'a>(
    fields: &[SortField],
    orders: &'a [StoredOrder],
    ranks: &'a [OrderRanks],
    field: SortField,
) -> Option<ColumnOrder<'a>> {
    let slot = fields.iter().position(|candidate| *candidate == field)?;
    let stored = orders.get(slot).filter(|order| order.field == field)?;
    let ranks = ranks.get(slot)?;
    Some(ColumnOrder { stored, ranks })
}

/// Returns the masked IDs in the order's direction.
pub(super) fn select(column: ColumnOrder<'_>, mask: &Bitmap, ascending: bool) -> Vec<LocationId> {
    let (order, ranks) = if ascending {
        (&column.stored.ascending, &column.ranks.ascending)
    } else {
        (&column.stored.descending, &column.ranks.descending)
    };
    let count = mask.count();
    if count == order.len() {
        return order.clone();
    }
    if count == 0 {
        return Vec::new();
    }
    // Sparse output pays only integer rank comparisons. Dense output scans the
    // permutation once; the conservative crossover avoids sorting broad results.
    if use_ranks(count, order.len()) {
        let mut ids = Vec::with_capacity(count);
        ids.extend(mask.ids());
        ids.sort_unstable_by_key(|id| ranks.get(id.0 as usize).copied().unwrap_or(u32::MAX));
        ids
    } else {
        let mut ids = Vec::with_capacity(count);
        ids.extend(order.iter().copied().filter(|id| mask.contains(*id)));
        ids
    }
}

pub(super) fn use_ranks(count: usize, total: usize) -> bool {
    count.saturating_mul(count.checked_ilog2().unwrap_or(0) as usize + 1) < total / 2
}

fn build_orders(dataset: &Dataset, keys: &SortKeys, fields: &[SortField]) -> Vec<StoredOrder> {
    let base: Vec<_> = dataset
        .stored
        .locations
        .iter()
        .map(|record| record.id)
        .collect();
    fields
        .iter()
        .map(|field| {
            let field = *field;
            let mut ascending = base.clone();
            let mut descending = base.clone();
            ascending
                .sort_unstable_by(|left, right| compare(dataset, keys, *left, *right, field, true));
            descending.sort_unstable_by(|left, right| {
                compare(dataset, keys, *left, *right, field, false)
            });
            StoredOrder {
                field,
                ascending,
                descending,
            }
        })
        .collect()
}

/// Inverse of a permutation built by `build_orders`.
fn inverse(order: &[LocationId]) -> Vec<u32> {
    let mut values = vec![0; order.len()];
    for (rank, id) in order.iter().enumerate() {
        if let Some(slot) = values.get_mut(id.0 as usize) {
            *slot = u32::try_from(rank).unwrap_or(u32::MAX);
        }
    }
    values
}

/// Inverse of an untrusted order, built in the one pass that checks it.
///
/// A slot still holding the sentinel has not been assigned, so a second write to it is a
/// duplicate ID; with the length equal to `count`, no duplicate and no out-of-range ID means
/// every slot was assigned exactly once.
fn checked_inverse(order: &[LocationId], count: usize) -> Result<Vec<u32>, AppError> {
    const UNASSIGNED: u32 = u32::MAX;
    if order.len() != count {
        return Err(AppError::InvalidData(
            "sort order has an invalid length".to_owned(),
        ));
    }
    let mut ranks = vec![UNASSIGNED; count];
    for (rank, id) in order.iter().enumerate() {
        let rank = match u32::try_from(rank) {
            Ok(rank) if rank != UNASSIGNED => rank,
            Ok(_) | Err(_) => {
                return Err(AppError::InvalidData(
                    "sort order is too long for 32-bit ranks".to_owned(),
                ));
            }
        };
        let slot = usize::try_from(id.0)
            .ok()
            .and_then(|index| ranks.get_mut(index));
        match slot {
            Some(slot) if *slot == UNASSIGNED => *slot = rank,
            Some(_) => {
                return Err(AppError::InvalidData(
                    "sort order contains a duplicate location ID".to_owned(),
                ));
            }
            None => {
                return Err(AppError::InvalidData(
                    "sort order contains an out-of-range location ID".to_owned(),
                ));
            }
        }
    }
    Ok(ranks)
}

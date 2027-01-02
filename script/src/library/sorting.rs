use crate::heap::Value;
use crate::letters::Letters;
use crate::run::{Done, Engine};
use alloc::vec::Vec;
use core::cmp::Ordering;

impl Engine {
    pub fn sorted(&mut self, values: Vec<Value>, compare: Value) -> Done<Vec<Value>> {
        let count = values.len();
        let mut values: Vec<Value> = values
            .into_iter()
            .filter(|value| *value != Value::Undefined)
            .collect();
        self.keep(&values);
        if compare == Value::Undefined {
            let mut pairs: Vec<(Letters, Value)> = Vec::with_capacity(values.len());
            for value in values {
                pairs.push((self.letters(value)?, value));
            }
            pairs.sort_by(|one, two| one.0.cmp(&two.0));
            values = pairs.into_iter().map(|(_, value)| value).collect();
        } else {
            values = self.merge_sorted(values, &mut |engine, one, two| {
                let order = engine.call(compare, Value::Undefined, &[one, two])?;
                let order = engine.to_number(order)?;
                Ok(if order < 0.0 {
                    Ordering::Less
                } else if order > 0.0 {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                })
            })?;
        }
        values.resize(count, Value::Undefined);
        Ok(values)
    }

    pub fn merge_sorted(
        &mut self,
        mut values: Vec<Value>,
        compare: &mut dyn FnMut(&mut Self, Value, Value) -> Done<Ordering>,
    ) -> Done<Vec<Value>> {
        const SHORT: usize = 6;
        for start in (0..values.len()).step_by(SHORT) {
            let end = (start + SHORT).min(values.len());
            for place in start + 1..end {
                let mut here = place;
                while here > start
                    && compare(self, values[here - 1], values[here])? == Ordering::Greater
                {
                    values.swap(here - 1, here);
                    here -= 1;
                }
            }
        }
        let mut width = SHORT;
        while width < values.len() {
            let mut next = Vec::with_capacity(values.len());
            for pair in values.chunks(width * 2) {
                let (one, two) = pair.split_at(width.min(pair.len()));
                let (mut first, mut second) = (0, 0);
                while first < one.len() && second < two.len() {
                    if compare(self, one[first], two[second])? == Ordering::Greater {
                        next.push(two[second]);
                        second += 1;
                    } else {
                        next.push(one[first]);
                        first += 1;
                    }
                }
                next.extend_from_slice(&one[first..]);
                next.extend_from_slice(&two[second..]);
            }
            values = next;
            width *= 2;
        }
        Ok(values)
    }
}

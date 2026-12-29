//! Produit par « nova build » depuis examples/next/journaux.nova.
#![forbid(unsafe_code)]
#![allow(warnings)]

mod counts;
mod host;
mod platform;
mod runtime;
mod services;
mod support;
mod texts;

use std::collections::VecDeque;

use crate::runtime::{self as rt, Key, Table, mix};
use crate::support::*;
use crate::texts::*;

static FILES: [&str; 2] = ["examples/next/journaux.nova", "library.nova"];
static SITES: [Site; 14] = [(0, 43, 18), (0, 46, 33), (0, 47, 33), (0, 49, 39), (0, 52, 37), (0, 17, 34), (0, 17, 59), (0, 18, 32), (0, 18, 57), (0, 19, 36), (0, 19, 62), (0, 20, 37), (0, 20, 27), (0, 20, 64), ];

#[derive(Clone, Debug, PartialEq, Eq)]
struct D13<'t> {
    f0: Text<'t>,
    f1: i64,
}

impl Key for D13<'_> {
    fn hash(&self) -> u64 {
        let mut hash = 7;
        hash = mix(hash, self.f0.hash());
        hash = mix(hash, self.f1.hash());
        hash
    }
}

fn script() {
    begin(&SITES, &FILES);
    let depth: u32 = 0;
    let mut valid_0: i64 = 0_i64;
    let mut errors_1: i64 = 0_i64;
    let mut total_2: i64 = 0_i64;
    let mut refused_3: i64 = 0_i64;
    {
        let mut r1 = lend(rows(65536_i64, 0));
        {
            'l2: while let Some(s3) = r1.row() {
                let given_4 = &s3;
                match checked_r0(given_4) {
                    Ok(entry_5) => {
                        valid_0 = valid_0.plus(1_i64, 1);
                        total_2 = total_2.plus((entry_5.f1), 2);
                        if (bytes(&entry_5.f0) == bytes("ERR")) {
                            errors_1 = errors_1.plus(1_i64, 3);
                        }
                    }
                    Err(_) => {
                        refused_3 = refused_3.plus(1_i64, 4);
                    }
                }
            }
        }
    }
    { let mut t4 = scratch(); push_int(&mut t4, valid_0); push_text(&mut t4, " "); push_int(&mut t4, errors_1); push_text(&mut t4, " "); push_int(&mut t4, total_2); push_text(&mut t4, " "); push_int(&mut t4, refused_3); show(&t4[..]); recycle(t4); };
    finish();
}

#[inline(always)]
fn checked_r0<'t>(given_0: &Read<'t>) -> Result<D13<'t>, Text<'t>> {
    match given_0 {
        Read::Line(content_1) => {
            return entry_r1(content_1);
        }
        Read::Broken(reason_2) => {
            return Err::<D13, Text>(reason_2.clone());
        }
        Read::Unreadable(reason_3) => {
            return Err::<D13, Text>(reason_3.clone());
        }
    }
    never()
}

#[inline(always)]
fn entry_r1<'t>(line_0: &Text<'t>) -> Result<D13<'t>, Text<'t>> {
    let c1 = seek(line_0, "|", 0);
    let level_1: Text = (match orFail_r2m3(5, before_at(line_0, c1), Text::Static("durée absente")) { Ok(value) => value, Err(reason) => return Err(reason) });
    let rest_2: Text = (match orFail_r2m3(7, after_at(line_0, c1, 1), Text::Static("durée absente")) { Ok(value) => value, Err(reason) => return Err(reason) });
    let written_3: Text = (match orFail_r2m3(9, before(&rest_2, "|"), Text::Static("message absent")) { Ok(value) => value, Err(reason) => return Err(reason) });
    let duration_4: i64 = (match orFail_r4m2(11, &natural_r3(12, &written_3), Text::Static("durée illisible")) { Ok(value) => value, Err(reason) => return Err(reason) });
    if (((bytes(&level_1) != bytes("INFO")) && (bytes(&level_1) != bytes("WARN"))) && (bytes(&level_1) != bytes("ERR"))) {
        return Err::<D13, Text>(Text::Static("niveau inconnu"));
    }
    if ((((&written_3).len() as i64) > 5_i64) || (duration_4 > 60000_i64)) {
        return Err::<D13, Text>(Text::Static("durée trop longue"));
    }
    return Ok::<D13, Text>(D13 { f0: level_1, f1: duration_4 });
    never()
}

#[inline(always)]
fn natural_r3(at: u32, whole_0: &Text<'_>) -> Option<i64> {
    if starts(whole_0, "-") {
        return None::<i64>;
    }
    return rt::decimal(whole_0);
    never()
}

#[inline(always)]
fn orFail_r4m2(at: u32, value_0: &Option<i64>, reason_1: Text<'static>) -> Result<i64, Text<'static>> {
    match value_0 {
        Some(found_2) => {
            let found_2 = *found_2;
            return Ok::<i64, Text<'static>>(found_2);
        }
        None => {
            return Err::<i64, Text<'static>>(reason_1);
        }
    }
    never()
}

#[inline(always)]
fn orFail_r2m3<'t>(at: u32, value_0: Option<Text<'t>>, reason_1: Text<'t>) -> Result<Text<'t>, Text<'t>> {
    match value_0 {
        Some(found_2) => {
            return Ok::<Text, Text>(found_2);
        }
        None => {
            return Err::<Text, Text>(reason_1);
        }
    }
    never()
}

pub fn main() {
    crate::platform::run(script);
}

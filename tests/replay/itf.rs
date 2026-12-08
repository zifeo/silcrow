//! Reading Quint ITF traces (https://apalache-mc.org/docs/adr/015adr-trace.html) into the state
//! spec/silcrow.qnt names.
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Law {
    pub id: i64,
    pub struck: bool,
    pub ver: i64,
    /// Newest first, as the head writes them.
    pub aliases: Vec<i64>,
    /// Each letter's `st + 3 * body` (silcrowCore.qnt, `al`).
    pub als: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub laws: BTreeMap<i64, Law>,
    /// Each slot's `10 * id + letter code` (silcrowCore.qnt, `ptr`).
    pub ptrs: BTreeMap<String, i64>,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub kind: String,
    pub branch: String,
    pub law: i64,
    pub letter: String,
    /// The sentence `declare` wrote.
    pub ver: i64,
    /// For `declare` and `addClause`, the new clause has a body.
    pub flag: bool,
    pub done: bool,
    pub why: String,
    pub errs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct State {
    pub trees: BTreeMap<String, Tree>,
    pub last: Step,
}

fn var<'a>(state: &'a Value, name: &str) -> &'a Value {
    state
        .as_object()
        .expect("state object")
        .iter()
        .find(|(k, _)| k.rsplit("::").next() == Some(name))
        .unwrap_or_else(|| panic!("no variable {name}"))
        .1
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Object(o) => o["#bigint"].as_str().expect("bigint").parse().expect("int"),
        Value::Number(n) => n.as_i64().expect("int"),
        _ => panic!("not an int: {v}"),
    }
}

fn string(v: &Value) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_owned()
}

fn boolean(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("not a bool: {v}"))
}

fn pairs(v: &Value) -> impl Iterator<Item = (&Value, &Value)> {
    v["#map"]
        .as_array()
        .expect("map")
        .iter()
        .map(|kv| (&kv[0], &kv[1]))
}

fn set(v: &Value) -> impl Iterator<Item = &Value> {
    v["#set"].as_array().expect("set").iter()
}

fn law(v: &Value) -> Law {
    Law {
        id: int(&v["id"]),
        struck: string(&v["st"]) == "struck",
        ver: int(&v["ver"]),
        aliases: v["aliases"]
            .as_array()
            .expect("list")
            .iter()
            .map(int)
            .collect(),
        als: pairs(&v["als"]).map(|(k, a)| (string(k), int(a))).collect(),
    }
}

fn tree(v: &Value) -> Tree {
    Tree {
        laws: pairs(&v["laws"]).map(|(k, l)| (int(k), law(l))).collect(),
        ptrs: pairs(&v["ptrs"])
            .map(|(k, p)| (string(k), int(p)))
            .collect(),
    }
}

pub fn states(trace: &Value) -> Vec<State> {
    trace["states"]
        .as_array()
        .expect("states")
        .iter()
        .map(|s| {
            let l = var(s, "last");
            let mut errs: Vec<String> = set(&l["errs"]).map(string).collect();
            errs.sort();
            State {
                trees: pairs(var(s, "trees"))
                    .map(|(b, t)| (string(b), tree(t)))
                    .collect(),
                last: Step {
                    kind: string(&l["kind"]),
                    branch: string(&l["branch"]),
                    law: int(&l["law"]),
                    letter: string(&l["letter"]),
                    ver: int(&l["ver"]),
                    flag: boolean(&l["flag"]),
                    done: boolean(&l["done"]),
                    why: string(&l["why"]),
                    errs,
                },
            }
        })
        .collect()
}

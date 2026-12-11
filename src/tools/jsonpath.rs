use serde_json::Value;

#[derive(Clone, Debug)]
enum Segment {
    Child(String),
    Wildcard,
    RecursiveChild(String),
    RecursiveWildcard,
    Index(isize),
    Union(Vec<UnionItem>),
    Slice(Option<isize>, Option<isize>, isize),
    Filter(FilterExpr),
}

#[derive(Clone, Debug)]
enum UnionItem {
    Index(isize),
    Key(String),
}

#[derive(Clone, Debug)]
enum FilterExpr {
    Or(Box<FilterExpr>, Box<FilterExpr>),
    And(Box<FilterExpr>, Box<FilterExpr>),
    Not(Box<FilterExpr>),
    Cmp(FilterOperand, CmpOp, FilterOperand),
    Truthy(FilterOperand),
}

#[derive(Clone, Copy, Debug)]
enum CmpOp {
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug)]
enum FilterOperand {
    Path(Vec<String>),
    Literal(Value),
}

fn parse_segments(query: &str) -> Result<Vec<Segment>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("JSONPath expression is empty".to_string());
    }
    let bytes = q.as_bytes();
    let len = bytes.len();
    let mut i = if bytes[0] == b'$' { 1 } else { 0 };
    let mut segs = Vec::new();

    while i < len {
        if bytes[i] == b'.' {
            if i + 1 < len && bytes[i + 1] == b'.' {
                i += 2;
                if i < len && bytes[i] == b'*' {
                    i += 1;
                    segs.push(Segment::RecursiveWildcard);
                } else if i < len && bytes[i] == b'[' {
                    segs.push(Segment::RecursiveWildcard);
                } else {
                    let start = i;
                    while i < len && bytes[i] != b'.' && bytes[i] != b'[' {
                        i += 1;
                    }
                    let name = q[start..i].trim();
                    if name.is_empty() {
                        return Err("Expected key after `..`".to_string());
                    }
                    segs.push(Segment::RecursiveChild(name.to_string()));
                }
            } else {
                i += 1;
                if i < len && bytes[i] == b'*' {
                    i += 1;
                    segs.push(Segment::Wildcard);
                } else {
                    let start = i;
                    while i < len && bytes[i] != b'.' && bytes[i] != b'[' {
                        i += 1;
                    }
                    let name = q[start..i].trim();
                    if !name.is_empty() {
                        segs.push(Segment::Child(name.to_string()));
                    }
                }
            }
            continue;
        }

        if bytes[i] == b'[' {
            i += 1;
            let mut depth = 1_usize;
            let mut in_sq = false;
            let mut in_dq = false;
            let start = i;
            while i < len && depth > 0 {
                let b = bytes[i];
                if b == b'\\' && (in_sq || in_dq) && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b == b'\'' && !in_dq {
                    in_sq = !in_sq;
                } else if b == b'"' && !in_sq {
                    in_dq = !in_dq;
                } else if !in_sq && !in_dq {
                    if b == b'[' {
                        depth += 1;
                    } else if b == b']' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                i += 1;
            }
            if depth != 0 {
                return Err("Unclosed `[` in JSONPath".to_string());
            }
            let inner = q[start..i].trim();
            i += 1; // skip `]`

            if inner == "*" {
                segs.push(Segment::Wildcard);
            } else if let Some(filter_body) = inner.strip_prefix('?') {
                let body = filter_body.trim();
                let unwrapped = if body.starts_with('(') && body.ends_with(')') {
                    &body[1..body.len() - 1]
                } else {
                    body
                };
                segs.push(Segment::Filter(parse_filter_expr(unwrapped)?));
            } else if inner.contains(':') && !inner.starts_with('\'') && !inner.starts_with('"') {
                let parts: Vec<&str> = inner.split(':').collect();
                if parts.len() > 3 {
                    return Err(format!("Invalid slice `[{inner}]`"));
                }
                let start_idx = if parts[0].trim().is_empty() {
                    None
                } else {
                    Some(
                        parts[0]
                            .trim()
                            .parse::<isize>()
                            .map_err(|_| format!("Invalid slice start `{}`", parts[0]))?,
                    )
                };
                let end_idx = if parts.get(1).map(|s| s.trim().is_empty()).unwrap_or(true) {
                    None
                } else {
                    Some(
                        parts[1]
                            .trim()
                            .parse::<isize>()
                            .map_err(|_| format!("Invalid slice end `{}`", parts[1]))?,
                    )
                };
                let step = if parts.get(2).map(|s| s.trim().is_empty()).unwrap_or(true) {
                    1
                } else {
                    parts[2]
                        .trim()
                        .parse::<isize>()
                        .map_err(|_| format!("Invalid slice step `{}`", parts[2]))?
                };
                if step == 0 {
                    return Err("Slice step cannot be 0".to_string());
                }
                segs.push(Segment::Slice(start_idx, end_idx, step));
            } else if inner.contains(',') {
                let items = split_union_items(inner)?;
                segs.push(Segment::Union(items));
            } else if (inner.starts_with('\'') && inner.ends_with('\''))
                || (inner.starts_with('"') && inner.ends_with('"'))
            {
                let key = inner[1..inner.len() - 1].to_string();
                segs.push(Segment::Child(key));
            } else {
                let idx = inner
                    .parse::<isize>()
                    .map_err(|_| format!("Invalid JSONPath bracket token `[{inner}]`"))?;
                segs.push(Segment::Index(idx));
            }
            continue;
        }

        // Bare key directly after start when `$` omitted
        let start = i;
        while i < len && bytes[i] != b'.' && bytes[i] != b'[' {
            i += 1;
        }
        let name = q[start..i].trim();
        if !name.is_empty() {
            segs.push(Segment::Child(name.to_string()));
        }
    }

    Ok(segs)
}

fn split_union_items(inner: &str) -> Result<Vec<UnionItem>, String> {
    let mut out = Vec::new();
    for raw in inner.split(',') {
        let t = raw.trim();
        if (t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"')) {
            out.push(UnionItem::Key(t[1..t.len() - 1].to_string()));
        } else {
            let idx = t
                .parse::<isize>()
                .map_err(|_| format!("Invalid union item `{t}` in JSONPath"))?;
            out.push(UnionItem::Index(idx));
        }
    }
    Ok(out)
}

fn parse_filter_expr(input: &str) -> Result<FilterExpr, String> {
    let s = input.trim();
    if let Some((left, right)) = split_top_level(s, "||") {
        return Ok(FilterExpr::Or(
            Box::new(parse_filter_expr(left)?),
            Box::new(parse_filter_expr(right)?),
        ));
    }
    if let Some((left, right)) = split_top_level(s, "&&") {
        return Ok(FilterExpr::And(
            Box::new(parse_filter_expr(left)?),
            Box::new(parse_filter_expr(right)?),
        ));
    }
    if let Some(rest) = s.strip_prefix('!') {
        return Ok(FilterExpr::Not(Box::new(parse_filter_expr(rest)?)));
    }
    if s.starts_with('(') && s.ends_with(')') && parens_wrap_whole(s) {
        return parse_filter_expr(&s[1..s.len() - 1]);
    }
    for (op_str, op) in [
        ("==", CmpOp::Eq),
        ("!=", CmpOp::Neq),
        ("<=", CmpOp::Le),
        (">=", CmpOp::Ge),
        ("<", CmpOp::Lt),
        (">", CmpOp::Gt),
    ] {
        if let Some((left, right)) = split_top_level(s, op_str) {
            return Ok(FilterExpr::Cmp(
                parse_operand(left)?,
                op,
                parse_operand(right)?,
            ));
        }
    }
    Ok(FilterExpr::Truthy(parse_operand(s)?))
}

fn parens_wrap_whole(s: &str) -> bool {
    let mut depth = 0_usize;
    let mut in_sq = false;
    let mut in_dq = false;
    let bytes = s.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'\'' && !in_dq {
            in_sq = !in_sq;
        } else if b == b'"' && !in_sq {
            in_dq = !in_dq;
        } else if !in_sq && !in_dq {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 && idx + 1 < bytes.len() {
                    return false;
                }
            }
        }
    }
    depth == 0
}

fn split_top_level<'a>(s: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let bytes = s.as_bytes();
    let nbytes = needle.as_bytes();
    let mut depth = 0_usize;
    let mut in_sq = false;
    let mut in_dq = false;
    let mut i = 0;
    while i + nbytes.len() <= bytes.len() {
        let b = bytes[i];
        if b == b'\\' && (in_sq || in_dq) && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_dq {
            in_sq = !in_sq;
        } else if b == b'"' && !in_sq {
            in_dq = !in_dq;
        } else if !in_sq && !in_dq {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && &bytes[i..i + nbytes.len()] == nbytes {
                return Some((&s[..i], &s[i + nbytes.len()..]));
            }
        }
        i += 1;
    }
    None
}

fn parse_operand(raw: &str) -> Result<FilterOperand, String> {
    let t = raw.trim();
    if t == "@" {
        return Ok(FilterOperand::Path(Vec::new()));
    }
    if let Some(rest) = t.strip_prefix("@.") {
        let path = rest.split('.').map(|s| s.trim().to_string()).collect();
        return Ok(FilterOperand::Path(path));
    }
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        return Ok(FilterOperand::Literal(Value::String(
            t[1..t.len() - 1].to_string(),
        )));
    }
    if t == "true" {
        return Ok(FilterOperand::Literal(Value::Bool(true)));
    }
    if t == "false" {
        return Ok(FilterOperand::Literal(Value::Bool(false)));
    }
    if t == "null" {
        return Ok(FilterOperand::Literal(Value::Null));
    }
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return Ok(FilterOperand::Literal(v));
    }
    Err(format!("Invalid JSONPath filter operand `{t}`"))
}

fn eval_operand<'a>(op: &'a FilterOperand, item: &'a Value) -> Option<Value> {
    match op {
        FilterOperand::Literal(v) => Some(v.clone()),
        FilterOperand::Path(path) => {
            let mut cur = item;
            for seg in path {
                match cur {
                    Value::Object(m) => cur = m.get(seg)?,
                    _ => return None,
                }
            }
            Some(cur.clone())
        }
    }
}

fn eval_filter(expr: &FilterExpr, item: &Value) -> bool {
    match expr {
        FilterExpr::Or(a, b) => eval_filter(a, item) || eval_filter(b, item),
        FilterExpr::And(a, b) => eval_filter(a, item) && eval_filter(b, item),
        FilterExpr::Not(a) => !eval_filter(a, item),
        FilterExpr::Truthy(op) => match eval_operand(op, item) {
            None | Some(Value::Null) | Some(Value::Bool(false)) => false,
            Some(_) => true,
        },
        FilterExpr::Cmp(lhs, op, rhs) => {
            let (Some(a), Some(b)) = (eval_operand(lhs, item), eval_operand(rhs, item)) else {
                return false;
            };
            match op {
                CmpOp::Eq => a == b,
                CmpOp::Neq => a != b,
                CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => {
                    if let (Some(ia), Some(ib)) = (a.as_i64(), b.as_i64()) {
                        match op {
                            CmpOp::Lt => ia < ib,
                            CmpOp::Le => ia <= ib,
                            CmpOp::Gt => ia > ib,
                            CmpOp::Ge => ia >= ib,
                            _ => false,
                        }
                    } else if let (Some(fa), Some(fb)) = (a.as_f64(), b.as_f64()) {
                        match op {
                            CmpOp::Lt => fa < fb,
                            CmpOp::Le => fa <= fb,
                            CmpOp::Gt => fa > fb,
                            CmpOp::Ge => fa >= fb,
                            _ => false,
                        }
                    } else if let (Some(sa), Some(sb)) = (a.as_str(), b.as_str()) {
                        match op {
                            CmpOp::Lt => sa < sb,
                            CmpOp::Le => sa <= sb,
                            CmpOp::Gt => sa > sb,
                            CmpOp::Ge => sa >= sb,
                            _ => false,
                        }
                    } else {
                        false
                    }
                }
            }
        }
    }
}

fn collect_descendants<'a>(root: &'a Value, out: &mut Vec<&'a Value>) {
    let mut stack = vec![root];
    while let Some(val) = stack.pop() {
        out.push(val);
        match val {
            Value::Array(arr) => {
                for item in arr.iter().rev() {
                    stack.push(item);
                }
            }
            Value::Object(map) => {
                for v in map.values().rev() {
                    stack.push(v);
                }
            }
            _ => {}
        }
    }
}

fn eval_segment<'a>(current: Vec<&'a Value>, seg: &Segment) -> Vec<&'a Value> {
    let mut next = Vec::new();
    for val in current {
        match seg {
            Segment::Child(key) => {
                if let Value::Object(map) = val {
                    if let Some(child) = map.get(key) {
                        next.push(child);
                    }
                }
            }
            Segment::Wildcard => match val {
                Value::Array(arr) => next.extend(arr.iter()),
                Value::Object(map) => next.extend(map.values()),
                _ => {}
            },
            Segment::RecursiveChild(key) => {
                let mut all = Vec::new();
                collect_descendants(val, &mut all);
                for node in all {
                    if let Value::Object(map) = node {
                        if let Some(child) = map.get(key) {
                            next.push(child);
                        }
                    }
                }
            }
            Segment::RecursiveWildcard => {
                collect_descendants(val, &mut next);
            }
            Segment::Index(idx) => {
                if let Value::Array(arr) = val {
                    let actual = if *idx < 0 {
                        arr.len() as isize + *idx
                    } else {
                        *idx
                    };
                    if actual >= 0 && (actual as usize) < arr.len() {
                        next.push(&arr[actual as usize]);
                    }
                }
            }
            Segment::Union(items) => {
                for item in items {
                    match (val, item) {
                        (Value::Array(arr), UnionItem::Index(idx)) => {
                            let actual = if *idx < 0 {
                                arr.len() as isize + *idx
                            } else {
                                *idx
                            };
                            if actual >= 0 && (actual as usize) < arr.len() {
                                next.push(&arr[actual as usize]);
                            }
                        }
                        (Value::Object(map), UnionItem::Key(k)) => {
                            if let Some(v) = map.get(k) {
                                next.push(v);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Segment::Slice(start_opt, end_opt, step) => {
                if let Value::Array(arr) = val {
                    let len = arr.len() as isize;
                    if *step > 0 {
                        let s = start_opt
                            .map(|v| if v < 0 { (len + v).max(0) } else { v.min(len) })
                            .unwrap_or(0);
                        let e = end_opt
                            .map(|v| if v < 0 { (len + v).max(0) } else { v.min(len) })
                            .unwrap_or(len);
                        let mut cur = s;
                        while cur < e {
                            if cur >= 0 && cur < len {
                                next.push(&arr[cur as usize]);
                            }
                            cur += *step;
                        }
                    } else {
                        let s = start_opt
                            .map(|v| {
                                if v < 0 {
                                    (len + v).max(-1)
                                } else {
                                    v.min(len - 1)
                                }
                            })
                            .unwrap_or(len - 1);
                        let e = end_opt
                            .map(|v| {
                                if v < 0 {
                                    (len + v).max(-1)
                                } else {
                                    v.min(len - 1)
                                }
                            })
                            .unwrap_or(-1);
                        let mut cur = s;
                        while cur > e {
                            if cur >= 0 && cur < len {
                                next.push(&arr[cur as usize]);
                            }
                            cur += *step;
                        }
                    }
                }
            }
            Segment::Filter(expr) => match val {
                Value::Array(arr) => {
                    for item in arr {
                        if eval_filter(expr, item) {
                            next.push(item);
                        }
                    }
                }
                Value::Object(map) => {
                    for item in map.values() {
                        if eval_filter(expr, item) {
                            next.push(item);
                        }
                    }
                }
                _ => {}
            },
        }
    }
    next
}

pub fn run_jsonpath(query: &str, root: &Value) -> Result<Value, String> {
    let segs = parse_segments(query)?;
    let mut current = vec![root];
    for seg in &segs {
        current = eval_segment(current, seg);
    }
    Ok(Value::Array(current.into_iter().cloned().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;

    #[test]
    fn jsonpath_queries_work() {
        let data: Value = serde_json::from_str(&default_sample_json()).unwrap();

        let names = run_jsonpath("$.catalog[*].name", &data).unwrap();
        assert_eq!(
            names,
            serde_json::json!(["Crimson Honeycrisp", "Golden Cavendish", "Emerald Lime"])
        );

        let calories = run_jsonpath("$..calories", &data).unwrap();
        assert_eq!(calories, serde_json::json!([52, 89, 30]));

        let low_cal = run_jsonpath("$.catalog[?(@.metrics.calories < 60)].name", &data).unwrap();
        assert_eq!(
            low_cal,
            serde_json::json!(["Crimson Honeycrisp", "Emerald Lime"])
        );
    }
}

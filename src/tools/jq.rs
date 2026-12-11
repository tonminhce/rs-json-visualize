use serde_json::{Map, Number, Value};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Dot,
    DotDot,
    Pipe,
    Comma,
    Colon,
    Semi,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Question,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    Ident(String),
    Str(String),
    Int(i64),
    Num(f64),
}

fn tokenize(input: &str) -> Result<Vec<Tok>, String> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut toks = Vec::new();

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'.' {
            if i + 1 < len && bytes[i + 1] == b'.' {
                toks.push(Tok::DotDot);
                i += 2;
            } else {
                toks.push(Tok::Dot);
                i += 1;
            }
            continue;
        }
        match b {
            b'|' => {
                toks.push(Tok::Pipe);
                i += 1;
            }
            b',' => {
                toks.push(Tok::Comma);
                i += 1;
            }
            b':' => {
                toks.push(Tok::Colon);
                i += 1;
            }
            b';' => {
                toks.push(Tok::Semi);
                i += 1;
            }
            b'(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            b'[' => {
                toks.push(Tok::LBracket);
                i += 1;
            }
            b']' => {
                toks.push(Tok::RBracket);
                i += 1;
            }
            b'{' => {
                toks.push(Tok::LBrace);
                i += 1;
            }
            b'}' => {
                toks.push(Tok::RBrace);
                i += 1;
            }
            b'?' => {
                toks.push(Tok::Question);
                i += 1;
            }
            b'+' => {
                toks.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                toks.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                toks.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                toks.push(Tok::Slash);
                i += 1;
            }
            b'%' => {
                toks.push(Tok::Percent);
                i += 1;
            }
            b'=' if i + 1 < len && bytes[i + 1] == b'=' => {
                toks.push(Tok::Eq);
                i += 2;
            }
            b'!' if i + 1 < len && bytes[i + 1] == b'=' => {
                toks.push(Tok::Neq);
                i += 2;
            }
            b'<' => {
                if i + 1 < len && bytes[i + 1] == b'=' {
                    toks.push(Tok::Le);
                    i += 2;
                } else {
                    toks.push(Tok::Lt);
                    i += 1;
                }
            }
            b'>' => {
                if i + 1 < len && bytes[i + 1] == b'=' {
                    toks.push(Tok::Ge);
                    i += 2;
                } else {
                    toks.push(Tok::Gt);
                    i += 1;
                }
            }
            b'"' | b'\'' => {
                let quote = b;
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < len {
                    let ch = bytes[i];
                    if ch == b'\\' && i + 1 < len {
                        let esc = bytes[i + 1];
                        match esc {
                            b'n' => s.push('\n'),
                            b't' => s.push('\t'),
                            b'r' => s.push('\r'),
                            b'\\' => s.push('\\'),
                            b'"' => s.push('"'),
                            b'\'' => s.push('\''),
                            other => s.push(other as char),
                        }
                        i += 2;
                        continue;
                    }
                    if ch == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    let rest = &input[i..];
                    let c = rest.chars().next().unwrap();
                    s.push(c);
                    i += c.len_utf8();
                }
                if !closed {
                    return Err("Unterminated string literal in jq expression".to_string());
                }
                toks.push(Tok::Str(s));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    if bytes[i] == b'.' && i + 1 < len && bytes[i + 1] == b'.' {
                        break;
                    }
                    i += 1;
                }
                let raw = &input[start..i];
                if !raw.contains('.') {
                    if let Ok(iv) = raw.parse::<i64>() {
                        toks.push(Tok::Int(iv));
                        continue;
                    }
                }
                let num: f64 = raw
                    .parse()
                    .map_err(|_| format!("Invalid number `{raw}` in jq expression"))?;
                toks.push(Tok::Num(num));
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                toks.push(Tok::Ident(input[start..i].to_string()));
            }
            other => {
                return Err(format!(
                    "Unexpected character `{}` in jq expression",
                    other as char
                ));
            }
        }
    }
    Ok(toks)
}

#[derive(Clone, Debug)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Debug)]
enum ObjKey {
    Static(String),
    Dynamic(Expr),
}

#[derive(Clone, Debug)]
enum PostfixStep {
    Field(String, bool /* optional */),
    Index(Expr, bool),
    Slice(Option<Expr>, Option<Expr>, bool),
    Iter(bool),
}

#[derive(Clone, Debug)]
enum Expr {
    Identity,
    RecursiveDescent,
    Literal(Value),
    Pipe(Box<Expr>, Box<Expr>),
    Comma(Box<Expr>, Box<Expr>),
    Array(Option<Box<Expr>>),
    Object(Vec<(ObjKey, Expr)>),
    Postfix(Box<Expr>, Vec<PostfixStep>),
    BinOp(Box<Expr>, BinOp, Box<Expr>),
    Neg(Box<Expr>),
    Call(String, Vec<Expr>),
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        if self.pos < self.toks.len() {
            let t = self.toks[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn eat(&mut self, expected: &Tok) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_pipe()
    }

    fn parse_pipe(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_comma()?;
        while self.eat(&Tok::Pipe) {
            let right = self.parse_comma()?;
            left = Expr::Pipe(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_comma(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_or()?;
        while self.eat(&Tok::Comma) {
            let right = self.parse_or()?;
            left = Expr::Comma(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Some(Tok::Ident(s)) if s == "or") {
            self.next();
            let right = self.parse_and()?;
            left = Expr::BinOp(Box::new(left), BinOp::Or, Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_cmp()?;
        while matches!(self.peek(), Some(Tok::Ident(s)) if s == "and") {
            self.next();
            let right = self.parse_cmp()?;
            left = Expr::BinOp(Box::new(left), BinOp::And, Box::new(right));
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Eq) => BinOp::Eq,
                Some(Tok::Neq) => BinOp::Neq,
                Some(Tok::Lt) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                Some(Tok::Gt) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                _ => break,
            };
            self.next();
            let right = self.parse_add()?;
            left = Expr::BinOp(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => BinOp::Add,
                Some(Tok::Minus) => BinOp::Sub,
                _ => break,
            };
            self.next();
            let right = self.parse_mul()?;
            left = Expr::BinOp(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => BinOp::Mul,
                Some(Tok::Slash) => BinOp::Div,
                Some(Tok::Percent) => BinOp::Mod,
                _ => break,
            };
            self.next();
            let right = self.parse_unary()?;
            left = Expr::BinOp(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat(&Tok::Minus) {
            let inner = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(inner)));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let base = self.parse_primary()?;
        let mut steps = Vec::new();
        self.parse_postfix_steps(&mut steps)?;
        if steps.is_empty() {
            Ok(base)
        } else {
            Ok(Expr::Postfix(Box::new(base), steps))
        }
    }

    fn parse_postfix_steps(&mut self, steps: &mut Vec<PostfixStep>) -> Result<(), String> {
        loop {
            if self.eat(&Tok::Dot) {
                let name = match self.next() {
                    Some(Tok::Ident(s)) | Some(Tok::Str(s)) => s,
                    other => return Err(format!("Expected field name after `.`, found {other:?}")),
                };
                let opt = self.eat(&Tok::Question);
                steps.push(PostfixStep::Field(name, opt));
                continue;
            }
            if self.eat(&Tok::LBracket) {
                if self.eat(&Tok::RBracket) {
                    let opt = self.eat(&Tok::Question);
                    steps.push(PostfixStep::Iter(opt));
                    continue;
                }
                let start = if matches!(self.peek(), Some(Tok::Colon)) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if self.eat(&Tok::Colon) {
                    let end = if matches!(self.peek(), Some(Tok::RBracket)) {
                        None
                    } else {
                        Some(self.parse_expr()?)
                    };
                    if !self.eat(&Tok::RBracket) {
                        return Err("Expected `]` after slice".to_string());
                    }
                    let opt = self.eat(&Tok::Question);
                    steps.push(PostfixStep::Slice(start, end, opt));
                } else {
                    if !self.eat(&Tok::RBracket) {
                        return Err("Expected `]` after index".to_string());
                    }
                    let opt = self.eat(&Tok::Question);
                    let idx_expr = start.ok_or_else(|| "Empty index expression".to_string())?;
                    steps.push(PostfixStep::Index(idx_expr, opt));
                }
                continue;
            }
            break;
        }
        Ok(())
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::DotDot) => Ok(Expr::RecursiveDescent),
            Some(Tok::Dot) => {
                let mut steps = Vec::new();
                match self.peek() {
                    Some(Tok::Ident(s)) => {
                        let name = s.clone();
                        self.next();
                        let opt = self.eat(&Tok::Question);
                        steps.push(PostfixStep::Field(name, opt));
                        self.parse_postfix_steps(&mut steps)?;
                        Ok(Expr::Postfix(Box::new(Expr::Identity), steps))
                    }
                    Some(Tok::Str(s)) => {
                        let name = s.clone();
                        self.next();
                        let opt = self.eat(&Tok::Question);
                        steps.push(PostfixStep::Field(name, opt));
                        self.parse_postfix_steps(&mut steps)?;
                        Ok(Expr::Postfix(Box::new(Expr::Identity), steps))
                    }
                    Some(Tok::LBracket) => {
                        self.parse_postfix_steps(&mut steps)?;
                        Ok(Expr::Postfix(Box::new(Expr::Identity), steps))
                    }
                    _ => Ok(Expr::Identity),
                }
            }
            Some(Tok::LParen) => {
                let inner = self.parse_expr()?;
                if !self.eat(&Tok::RParen) {
                    return Err("Expected `)`".to_string());
                }
                Ok(inner)
            }
            Some(Tok::LBracket) => {
                if self.eat(&Tok::RBracket) {
                    return Ok(Expr::Array(None));
                }
                let inner = self.parse_expr()?;
                if !self.eat(&Tok::RBracket) {
                    return Err("Expected `]`".to_string());
                }
                Ok(Expr::Array(Some(Box::new(inner))))
            }
            Some(Tok::LBrace) => {
                let mut entries = Vec::new();
                if !self.eat(&Tok::RBrace) {
                    loop {
                        let (key, val) = match self.next() {
                            Some(Tok::Ident(k)) => {
                                if self.eat(&Tok::Colon) {
                                    (ObjKey::Static(k), self.parse_or()?)
                                } else {
                                    let val_expr = Expr::Postfix(
                                        Box::new(Expr::Identity),
                                        vec![PostfixStep::Field(k.clone(), false)],
                                    );
                                    (ObjKey::Static(k), val_expr)
                                }
                            }
                            Some(Tok::Str(k)) => {
                                if !self.eat(&Tok::Colon) {
                                    return Err(format!("Expected `:` after object key \"{k}\""));
                                }
                                (ObjKey::Static(k), self.parse_or()?)
                            }
                            Some(Tok::LParen) => {
                                let k_expr = self.parse_expr()?;
                                if !self.eat(&Tok::RParen) {
                                    return Err(
                                        "Expected `)` around dynamic object key".to_string()
                                    );
                                }
                                if !self.eat(&Tok::Colon) {
                                    return Err("Expected `:` after dynamic object key".to_string());
                                }
                                (ObjKey::Dynamic(k_expr), self.parse_or()?)
                            }
                            other => {
                                return Err(format!("Expected object key, found {other:?}"));
                            }
                        };
                        entries.push((key, val));
                        if self.eat(&Tok::Comma) {
                            if self.eat(&Tok::RBrace) {
                                break;
                            }
                            continue;
                        }
                        if self.eat(&Tok::RBrace) {
                            break;
                        }
                        return Err("Expected `,` or `}` in object literal".to_string());
                    }
                }
                Ok(Expr::Object(entries))
            }
            Some(Tok::Str(s)) => Ok(Expr::Literal(Value::String(s))),
            Some(Tok::Int(iv)) => Ok(Expr::Literal(Value::Number(Number::from(iv)))),
            Some(Tok::Num(n)) => {
                let v = if n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
                    Value::Number(Number::from(n as i64))
                } else {
                    Number::from_f64(n)
                        .map(Value::Number)
                        .unwrap_or(Value::Null)
                };
                Ok(Expr::Literal(v))
            }
            Some(Tok::Ident(name)) => match name.as_str() {
                "true" => Ok(Expr::Literal(Value::Bool(true))),
                "false" => Ok(Expr::Literal(Value::Bool(false))),
                "null" => Ok(Expr::Literal(Value::Null)),
                _ => {
                    let mut args = Vec::new();
                    if self.eat(&Tok::LParen) && !self.eat(&Tok::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.eat(&Tok::Semi) {
                                continue;
                            }
                            if self.eat(&Tok::RParen) {
                                break;
                            }
                            return Err(format!("Expected `;` or `)` in call `{name}(...)`"));
                        }
                    }
                    Ok(Expr::Call(name, args))
                }
            },
            other => Err(format!("Unexpected token {other:?} in jq expression")),
        }
    }
}

fn is_truthy(v: &Value) -> bool {
    !matches!(v, Value::Null | Value::Bool(false))
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn num_to_value(n: f64) -> Value {
    if n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
        Value::Number(Number::from(n as i64))
    } else {
        Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn collect_recursive(root: &Value, out: &mut Vec<Value>) {
    let mut stack = vec![root];
    while let Some(v) = stack.pop() {
        out.push(v.clone());
        match v {
            Value::Array(arr) => {
                for item in arr.iter().rev() {
                    stack.push(item);
                }
            }
            Value::Object(map) => {
                for val in map.values().rev() {
                    stack.push(val);
                }
            }
            _ => {}
        }
    }
}

fn value_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn rank(v: &Value) -> u8 {
        match v {
            Value::Null => 0,
            Value::Bool(false) => 1,
            Value::Bool(true) => 2,
            Value::Number(_) => 3,
            Value::String(_) => 4,
            Value::Array(_) => 5,
            Value::Object(_) => 6,
        }
    }
    let ra = rank(a);
    let rb = rank(b);
    if ra != rb {
        return ra.cmp(&rb);
    }
    match (a, b) {
        (Value::Number(na), Value::Number(nb)) => {
            if let (Some(ia), Some(ib)) = (na.as_i64(), nb.as_i64()) {
                ia.cmp(&ib)
            } else if let (Some(ua), Some(ub)) = (na.as_u64(), nb.as_u64()) {
                ua.cmp(&ub)
            } else {
                na.as_f64()
                    .partial_cmp(&nb.as_f64())
                    .unwrap_or(Ordering::Equal)
            }
        }
        (Value::String(sa), Value::String(sb)) => sa.cmp(sb),
        (Value::Array(aa), Value::Array(ab)) => {
            for (x, y) in aa.iter().zip(ab.iter()) {
                let o = value_cmp(x, y);
                if o != Ordering::Equal {
                    return o;
                }
            }
            aa.len().cmp(&ab.len())
        }
        _ => Ordering::Equal,
    }
}

fn contains_value(haystack: &Value, needle: &Value) -> bool {
    match (haystack, needle) {
        (Value::String(h), Value::String(n)) => h.contains(n.as_str()),
        (Value::Array(ha), Value::Array(na)) => na
            .iter()
            .all(|n_item| ha.iter().any(|h_item| contains_value(h_item, n_item))),
        (Value::Object(ho), Value::Object(no)) => no
            .iter()
            .all(|(k, nv)| ho.get(k).map(|hv| contains_value(hv, nv)).unwrap_or(false)),
        _ => haystack == needle,
    }
}

fn eval_binop(op: &BinOp, a: &Value, b: &Value) -> Result<Value, String> {
    match op {
        BinOp::Eq => Ok(Value::Bool(a == b)),
        BinOp::Neq => Ok(Value::Bool(a != b)),
        BinOp::Lt => Ok(Value::Bool(value_cmp(a, b) == std::cmp::Ordering::Less)),
        BinOp::Le => Ok(Value::Bool(value_cmp(a, b) != std::cmp::Ordering::Greater)),
        BinOp::Gt => Ok(Value::Bool(value_cmp(a, b) == std::cmp::Ordering::Greater)),
        BinOp::Ge => Ok(Value::Bool(value_cmp(a, b) != std::cmp::Ordering::Less)),
        BinOp::And => Ok(Value::Bool(is_truthy(a) && is_truthy(b))),
        BinOp::Or => Ok(Value::Bool(is_truthy(a) || is_truthy(b))),
        BinOp::Add => match (a, b) {
            (Value::Null, x) | (x, Value::Null) => Ok(x.clone()),
            (Value::Number(x), Value::Number(y)) => Ok(num_to_value(
                x.as_f64().unwrap_or(0.0) + y.as_f64().unwrap_or(0.0),
            )),
            (Value::String(x), Value::String(y)) => Ok(Value::String(format!("{x}{y}"))),
            (Value::Array(x), Value::Array(y)) => {
                let mut res = x.clone();
                res.extend(y.iter().cloned());
                Ok(Value::Array(res))
            }
            (Value::Object(x), Value::Object(y)) => {
                let mut res = x.clone();
                for (k, v) in y {
                    res.insert(k.clone(), v.clone());
                }
                Ok(Value::Object(res))
            }
            _ => Err("Cannot add incompatible JSON types".to_string()),
        },
        BinOp::Sub => match (a, b) {
            (Value::Number(x), Value::Number(y)) => Ok(num_to_value(
                x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0),
            )),
            (Value::Array(x), Value::Array(y)) => {
                let res: Vec<Value> = x.iter().filter(|item| !y.contains(item)).cloned().collect();
                Ok(Value::Array(res))
            }
            _ => Err("Cannot subtract these JSON types".to_string()),
        },
        BinOp::Mul => match (a, b) {
            (Value::Number(x), Value::Number(y)) => Ok(num_to_value(
                x.as_f64().unwrap_or(0.0) * y.as_f64().unwrap_or(0.0),
            )),
            (Value::String(s), Value::Number(n)) | (Value::Number(n), Value::String(s)) => {
                let count = n.as_i64().unwrap_or(0).max(0) as usize;
                if count == 0 {
                    Ok(Value::Null)
                } else {
                    Ok(Value::String(s.repeat(count.min(1000))))
                }
            }
            _ => Err("Cannot multiply these JSON types".to_string()),
        },
        BinOp::Div => match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let denom = y.as_f64().unwrap_or(0.0);
                if denom == 0.0 {
                    Err("Division by zero".to_string())
                } else {
                    Ok(num_to_value(x.as_f64().unwrap_or(0.0) / denom))
                }
            }
            (Value::String(s), Value::String(sep)) => Ok(Value::Array(
                s.split(sep.as_str())
                    .map(|p| Value::String(p.to_string()))
                    .collect(),
            )),
            _ => Err("Cannot divide these JSON types".to_string()),
        },
        BinOp::Mod => match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let xi = x.as_i64().ok_or("Modulo requires integers")?;
                let yi = y.as_i64().ok_or("Modulo requires integers")?;
                if yi == 0 {
                    Err("Modulo by zero".to_string())
                } else {
                    Ok(Value::Number(Number::from(xi % yi)))
                }
            }
            _ => Err("Modulo requires numbers".to_string()),
        },
    }
}

fn eval_postfix_step(val: &Value, step: &PostfixStep, root: &Value) -> Result<Vec<Value>, String> {
    match step {
        PostfixStep::Field(k, opt) => match val {
            Value::Object(map) => Ok(vec![map.get(k).cloned().unwrap_or(Value::Null)]),
            Value::Null => Ok(vec![Value::Null]),
            _ if *opt => Ok(vec![]),
            _ => Err(format!("Cannot index field `{k}` on non-object")),
        },
        PostfixStep::Iter(opt) => match val {
            Value::Array(arr) => Ok(arr.clone()),
            Value::Object(map) => Ok(map.values().cloned().collect()),
            _ if *opt => Ok(vec![]),
            _ => Err("Cannot iterate over non-array/non-object with `[]`".to_string()),
        },
        PostfixStep::Index(idx_expr, opt) => {
            let idxs = eval_expr(idx_expr, root)?;
            let mut out = Vec::new();
            for iv in idxs {
                match (val, iv) {
                    (Value::Array(arr), Value::Number(n)) => {
                        let idx = n.as_f64().unwrap_or(0.0) as isize;
                        let actual = if idx < 0 {
                            arr.len() as isize + idx
                        } else {
                            idx
                        };
                        if actual >= 0 && (actual as usize) < arr.len() {
                            out.push(arr[actual as usize].clone());
                        } else {
                            out.push(Value::Null);
                        }
                    }
                    (Value::Object(map), Value::String(k)) => {
                        out.push(map.get(&k).cloned().unwrap_or(Value::Null));
                    }
                    (Value::Null, _) => out.push(Value::Null),
                    _ if *opt => {}
                    _ => return Err("Invalid index operation in jq".to_string()),
                }
            }
            Ok(out)
        }
        PostfixStep::Slice(start_expr, end_expr, opt) => {
            let start_vals = match start_expr {
                Some(e) => eval_expr(e, root)?,
                None => vec![Value::Null],
            };
            let end_vals = match end_expr {
                Some(e) => eval_expr(e, root)?,
                None => vec![Value::Null],
            };
            let mut out = Vec::new();
            for sv in &start_vals {
                for ev in &end_vals {
                    match val {
                        Value::Array(arr) => {
                            let len = arr.len() as isize;
                            let s = sv.as_f64().map(|f| f as isize).unwrap_or(0);
                            let e = ev.as_f64().map(|f| f as isize).unwrap_or(len);
                            let s = if s < 0 { (len + s).max(0) } else { s.min(len) } as usize;
                            let e = if e < 0 { (len + e).max(0) } else { e.min(len) } as usize;
                            if s <= e {
                                out.push(Value::Array(arr[s..e].to_vec()));
                            } else {
                                out.push(Value::Array(Vec::new()));
                            }
                        }
                        Value::String(text) => {
                            let chars: Vec<char> = text.chars().collect();
                            let len = chars.len() as isize;
                            let s = sv.as_f64().map(|f| f as isize).unwrap_or(0);
                            let e = ev.as_f64().map(|f| f as isize).unwrap_or(len);
                            let s = if s < 0 { (len + s).max(0) } else { s.min(len) } as usize;
                            let e = if e < 0 { (len + e).max(0) } else { e.min(len) } as usize;
                            if s <= e {
                                out.push(Value::String(chars[s..e].iter().collect()));
                            } else {
                                out.push(Value::String(String::new()));
                            }
                        }
                        _ if *opt => {}
                        _ => return Err("Cannot slice non-array/non-string".to_string()),
                    }
                }
            }
            Ok(out)
        }
    }
}

fn eval_expr(expr: &Expr, input: &Value) -> Result<Vec<Value>, String> {
    match expr {
        Expr::Identity => Ok(vec![input.clone()]),
        Expr::RecursiveDescent => {
            let mut out = Vec::new();
            collect_recursive(input, &mut out);
            Ok(out)
        }
        Expr::Literal(v) => Ok(vec![v.clone()]),
        Expr::Pipe(left, right) => {
            let mid = eval_expr(left, input)?;
            let mut out = Vec::new();
            for item in mid {
                out.extend(eval_expr(right, &item)?);
            }
            Ok(out)
        }
        Expr::Comma(left, right) => {
            let mut out = eval_expr(left, input)?;
            out.extend(eval_expr(right, input)?);
            Ok(out)
        }
        Expr::Array(inner) => match inner {
            None => Ok(vec![Value::Array(Vec::new())]),
            Some(e) => Ok(vec![Value::Array(eval_expr(e, input)?)]),
        },
        Expr::Object(entries) => {
            let mut results = vec![Map::new()];
            for (k_spec, val_expr) in entries {
                let keys: Vec<String> = match k_spec {
                    ObjKey::Static(s) => vec![s.clone()],
                    ObjKey::Dynamic(ke) => eval_expr(ke, input)?
                        .into_iter()
                        .map(|v| match v {
                            Value::String(s) => Ok(s),
                            _ => Err("Object key expression must evaluate to string".to_string()),
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                };
                let vals = eval_expr(val_expr, input)?;
                let mut next_results = Vec::with_capacity(results.len() * keys.len() * vals.len());
                for existing in &results {
                    for k in &keys {
                        for v in &vals {
                            let mut cloned = existing.clone();
                            cloned.insert(k.clone(), v.clone());
                            next_results.push(cloned);
                        }
                    }
                }
                results = next_results;
            }
            Ok(results.into_iter().map(Value::Object).collect())
        }
        Expr::Postfix(base, steps) => {
            let mut vals = eval_expr(base, input)?;
            for step in steps {
                let mut next = Vec::new();
                for v in vals {
                    next.extend(eval_postfix_step(&v, step, input)?);
                }
                vals = next;
            }
            Ok(vals)
        }
        Expr::BinOp(left, op, right) => {
            let lvals = eval_expr(left, input)?;
            let rvals = eval_expr(right, input)?;
            let mut out = Vec::with_capacity(lvals.len() * rvals.len());
            for lv in &lvals {
                for rv in &rvals {
                    out.push(eval_binop(op, lv, rv)?);
                }
            }
            Ok(out)
        }
        Expr::Neg(inner) => {
            let vals = eval_expr(inner, input)?;
            vals.into_iter()
                .map(|v| {
                    as_f64(&v)
                        .map(|n| num_to_value(-n))
                        .ok_or_else(|| "Unary `-` requires numeric value".to_string())
                })
                .collect()
        }
        Expr::Call(name, args) => eval_call(name, args, input),
    }
}

fn eval_call(name: &str, args: &[Expr], input: &Value) -> Result<Vec<Value>, String> {
    match name {
        "empty" => Ok(Vec::new()),
        "not" => Ok(vec![Value::Bool(!is_truthy(input))]),
        "type" => {
            let t = match input {
                Value::Null => "null",
                Value::Bool(_) => "boolean",
                Value::Number(_) => "number",
                Value::String(_) => "string",
                Value::Array(_) => "array",
                Value::Object(_) => "object",
            };
            Ok(vec![Value::String(t.to_string())])
        }
        "length" => {
            let len = match input {
                Value::Null => 0,
                Value::String(s) => s.chars().count(),
                Value::Array(a) => a.len(),
                Value::Object(m) => m.len(),
                Value::Number(n) => n.as_f64().unwrap_or(0.0).abs() as usize,
                Value::Bool(_) => return Err("Cannot compute length of boolean".to_string()),
            };
            Ok(vec![Value::Number(Number::from(len))])
        }
        "keys" => match input {
            Value::Object(m) => {
                let mut keys: Vec<String> = m.keys().cloned().collect();
                keys.sort();
                Ok(vec![Value::Array(
                    keys.into_iter().map(Value::String).collect(),
                )])
            }
            Value::Array(a) => Ok(vec![Value::Array(
                (0..a.len())
                    .map(|i| Value::Number(Number::from(i)))
                    .collect(),
            )]),
            _ => Err("`keys` requires object or array".to_string()),
        },
        "keys_unsorted" => match input {
            Value::Object(m) => Ok(vec![Value::Array(
                m.keys().cloned().map(Value::String).collect(),
            )]),
            Value::Array(a) => Ok(vec![Value::Array(
                (0..a.len())
                    .map(|i| Value::Number(Number::from(i)))
                    .collect(),
            )]),
            _ => Err("`keys_unsorted` requires object or array".to_string()),
        },
        "values" => match input {
            Value::Object(m) => Ok(vec![Value::Array(m.values().cloned().collect())]),
            Value::Array(a) => Ok(vec![Value::Array(a.clone())]),
            _ => Err("`values` requires object or array".to_string()),
        },
        "reverse" => match input {
            Value::Array(a) => {
                let mut r = a.clone();
                r.reverse();
                Ok(vec![Value::Array(r)])
            }
            Value::String(s) => Ok(vec![Value::String(s.chars().rev().collect())]),
            _ => Err("`reverse` requires array or string".to_string()),
        },
        "sort" => match input {
            Value::Array(a) => {
                let mut s = a.clone();
                s.sort_by(value_cmp);
                Ok(vec![Value::Array(s)])
            }
            _ => Err("`sort` requires array".to_string()),
        },
        "sort_by" => {
            let f = args.first().ok_or("`sort_by` expects 1 filter argument")?;
            let Value::Array(arr) = input else {
                return Err("`sort_by` requires array input".to_string());
            };
            let mut keyed: Vec<(Value, Value)> = Vec::with_capacity(arr.len());
            for item in arr {
                let k = eval_expr(f, item)?
                    .into_iter()
                    .next()
                    .unwrap_or(Value::Null);
                keyed.push((k, item.clone()));
            }
            keyed.sort_by(|a, b| value_cmp(&a.0, &b.0));
            Ok(vec![Value::Array(
                keyed.into_iter().map(|(_, v)| v).collect(),
            )])
        }
        "unique" => match input {
            Value::Array(a) => {
                let mut out = Vec::new();
                for item in a {
                    if !out.contains(item) {
                        out.push(item.clone());
                    }
                }
                Ok(vec![Value::Array(out)])
            }
            _ => Err("`unique` requires array".to_string()),
        },
        "unique_by" => {
            let f = args
                .first()
                .ok_or("`unique_by` expects 1 filter argument")?;
            let Value::Array(arr) = input else {
                return Err("`unique_by` requires array input".to_string());
            };
            let mut seen = Vec::new();
            let mut out = Vec::new();
            for item in arr {
                let k = eval_expr(f, item)?
                    .into_iter()
                    .next()
                    .unwrap_or(Value::Null);
                if !seen.contains(&k) {
                    seen.push(k);
                    out.push(item.clone());
                }
            }
            Ok(vec![Value::Array(out)])
        }
        "first" => match input {
            Value::Array(a) => Ok(vec![a.first().cloned().unwrap_or(Value::Null)]),
            _ => Err("`first` requires array".to_string()),
        },
        "last" => match input {
            Value::Array(a) => Ok(vec![a.last().cloned().unwrap_or(Value::Null)]),
            _ => Err("`last` requires array".to_string()),
        },
        "min" => match input {
            Value::Array(a) => Ok(vec![a
                .iter()
                .min_by(|x, y| value_cmp(x, y))
                .cloned()
                .unwrap_or(Value::Null)]),
            _ => Err("`min` requires array".to_string()),
        },
        "max" => match input {
            Value::Array(a) => Ok(vec![a
                .iter()
                .max_by(|x, y| value_cmp(x, y))
                .cloned()
                .unwrap_or(Value::Null)]),
            _ => Err("`max` requires array".to_string()),
        },
        "add" => match input {
            Value::Array(arr) => {
                if arr.is_empty() {
                    return Ok(vec![Value::Null]);
                }
                let mut acc = arr[0].clone();
                for item in &arr[1..] {
                    acc = eval_binop(&BinOp::Add, &acc, item)?;
                }
                Ok(vec![acc])
            }
            _ => Err("`add` requires array".to_string()),
        },
        "flatten" => match input {
            Value::Array(arr) => {
                let depth = if let Some(arg) = args.first() {
                    eval_expr(arg, input)?
                        .first()
                        .and_then(|v| v.as_u64())
                        .unwrap_or(usize::MAX as u64) as usize
                } else {
                    usize::MAX
                };
                fn flat(items: &[Value], depth: usize, out: &mut Vec<Value>) {
                    for item in items {
                        if depth > 0 {
                            if let Value::Array(sub) = item {
                                flat(sub, depth - 1, out);
                                continue;
                            }
                        }
                        out.push(item.clone());
                    }
                }
                let mut out = Vec::new();
                flat(arr, depth, &mut out);
                Ok(vec![Value::Array(out)])
            }
            _ => Err("`flatten` requires array".to_string()),
        },
        "map" => {
            let f = args.first().ok_or("`map` requires a filter argument")?;
            let Value::Array(arr) = input else {
                return Err("`map` requires array input".to_string());
            };
            let mut out = Vec::new();
            for item in arr {
                out.extend(eval_expr(f, item)?);
            }
            Ok(vec![Value::Array(out)])
        }
        "select" => {
            let cond = args
                .first()
                .ok_or("`select` requires a condition argument")?;
            let vals = eval_expr(cond, input)?;
            if vals.iter().any(is_truthy) {
                Ok(vec![input.clone()])
            } else {
                Ok(Vec::new())
            }
        }
        "to_entries" => match input {
            Value::Object(map) => {
                let arr: Vec<Value> = map
                    .iter()
                    .map(|(k, v)| {
                        let mut m = Map::new();
                        m.insert("key".to_string(), Value::String(k.clone()));
                        m.insert("value".to_string(), v.clone());
                        Value::Object(m)
                    })
                    .collect();
                Ok(vec![Value::Array(arr)])
            }
            _ => Err("`to_entries` requires object input".to_string()),
        },
        "from_entries" => match input {
            Value::Array(arr) => {
                let mut map = Map::new();
                for item in arr {
                    if let Value::Object(obj) = item {
                        let key = obj
                            .get("key")
                            .or_else(|| obj.get("name"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let val = obj.get("value").cloned().unwrap_or(Value::Null);
                        map.insert(key, val);
                    }
                }
                Ok(vec![Value::Object(map)])
            }
            _ => Err("`from_entries` requires array input".to_string()),
        },
        "has" => {
            let arg = args.first().ok_or("`has` requires key/index argument")?;
            let keys = eval_expr(arg, input)?;
            let mut out = Vec::new();
            for kv in keys {
                let res = match (input, kv) {
                    (Value::Object(map), Value::String(k)) => map.contains_key(&k),
                    (Value::Array(arr), Value::Number(n)) => {
                        let idx = n.as_i64().unwrap_or(-1);
                        idx >= 0 && (idx as usize) < arr.len()
                    }
                    _ => false,
                };
                out.push(Value::Bool(res));
            }
            Ok(out)
        }
        "contains" => {
            let arg = args.first().ok_or("`contains` requires argument")?;
            let needles = eval_expr(arg, input)?;
            Ok(needles
                .into_iter()
                .map(|n| Value::Bool(contains_value(input, &n)))
                .collect())
        }
        "startswith" => {
            let arg = args
                .first()
                .ok_or("`startswith` requires string argument")?;
            let prefixes = eval_expr(arg, input)?;
            let s = input.as_str().ok_or("`startswith` requires string input")?;
            Ok(prefixes
                .into_iter()
                .map(|p| Value::Bool(p.as_str().map(|ps| s.starts_with(ps)).unwrap_or(false)))
                .collect())
        }
        "endswith" => {
            let arg = args.first().ok_or("`endswith` requires string argument")?;
            let suffixes = eval_expr(arg, input)?;
            let s = input.as_str().ok_or("`endswith` requires string input")?;
            Ok(suffixes
                .into_iter()
                .map(|p| Value::Bool(p.as_str().map(|ps| s.ends_with(ps)).unwrap_or(false)))
                .collect())
        }
        "tostring" => Ok(vec![Value::String(match input {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })]),
        "tonumber" => match input {
            Value::Number(_) => Ok(vec![input.clone()]),
            Value::String(s) => {
                let f: f64 = s
                    .trim()
                    .parse()
                    .map_err(|_| format!("Cannot parse `{s}` as number"))?;
                Ok(vec![num_to_value(f)])
            }
            _ => Err("`tonumber` requires string or number".to_string()),
        },
        _ => Err(format!("Unsupported jq function `{name}`")),
    }
}

pub fn run_jq(query: &str, input: &Value) -> Result<Value, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(input.clone());
    }
    let toks = tokenize(trimmed)?;
    let mut parser = Parser { toks, pos: 0 };
    let expr = parser.parse_expr()?;
    if parser.pos < parser.toks.len() {
        return Err(format!(
            "Unexpected trailing token `{:?}` in jq expression",
            parser.toks[parser.pos]
        ));
    }
    let results = eval_expr(&expr, input)?;
    match results.len() {
        0 => Ok(Value::Null),
        1 => Ok(results.into_iter().next().unwrap()),
        _ => Ok(Value::Array(results)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;

    #[test]
    fn jq_queries_work() {
        let data: Value = serde_json::from_str(&default_sample_json()).unwrap();

        let names = run_jq(".catalog | map(.name)", &data).unwrap();
        assert_eq!(
            names,
            serde_json::json!(["Crimson Honeycrisp", "Golden Cavendish", "Emerald Lime"])
        );

        let filtered = run_jq(
            ".catalog | map(select(.metrics.calories > 50)) | length",
            &data,
        )
        .unwrap();
        assert_eq!(filtered, serde_json::json!(2));

        let sorted = run_jq(
            ".catalog | sort_by(.metrics.calories) | first | .name",
            &data,
        )
        .unwrap();
        assert_eq!(sorted, serde_json::json!("Emerald Lime"));

        let big_data =
            serde_json::json!([{"id": 9007199254740993_i64}, {"id": 9007199254740992_i64}]);
        let exact = run_jq(
            ". | map(select(.id == 9007199254740993)) | length",
            &big_data,
        )
        .unwrap();
        assert_eq!(exact, serde_json::json!(1));
    }
}

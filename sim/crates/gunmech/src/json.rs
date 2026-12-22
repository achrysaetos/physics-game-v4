//! The smallest JSON reader that can load a gun spec. Panics name the missing path.

pub enum Json {
    Num(f64),
    Str(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
    Other,
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        let hit = self.s.get(self.i) == Some(&c);
        self.i += hit as usize;
        hit
    }

    fn string(&mut self) -> String {
        assert!(self.eat(b'"'), "json: expected string at byte {}", self.i);
        let mut out = Vec::new();
        while self.s[self.i] != b'"' {
            if self.s[self.i] == b'\\' {
                self.i += 1;
            }
            out.push(self.s[self.i]);
            self.i += 1;
        }
        self.i += 1;
        String::from_utf8(out).expect("json: utf-8")
    }

    fn value(&mut self) -> Json {
        self.ws();
        match self.s[self.i] {
            b'{' => {
                self.i += 1;
                let mut map = Vec::new();
                while !self.eat(b'}') {
                    let key = self.string();
                    assert!(self.eat(b':'), "json: expected ':' after {key}");
                    map.push((key, self.value()));
                    self.eat(b',');
                }
                Json::Map(map)
            }
            b'[' => {
                self.i += 1;
                let mut list = Vec::new();
                while !self.eat(b']') {
                    list.push(self.value());
                    self.eat(b',');
                }
                Json::List(list)
            }
            b'"' => Json::Str(self.string()),
            _ => {
                let start = self.i;
                while self.i < self.s.len() && !b",]} \n\r\t".contains(&self.s[self.i]) {
                    self.i += 1;
                }
                let word = std::str::from_utf8(&self.s[start..self.i]).unwrap();
                word.parse().map(Json::Num).unwrap_or(Json::Other)
            }
        }
    }
}

impl Json {
    pub fn parse(text: &str) -> Json {
        Reader { s: text.as_bytes(), i: 0 }.value()
    }

    pub fn at(&self, path: &str) -> &Json {
        path.split('.').fold(self, |node, key| match node {
            Json::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
        .unwrap_or_else(|| panic!("spec: no field {path}")))
    }

    pub fn has(&self, key: &str) -> bool {
        matches!(self, Json::Map(m) if m.iter().any(|(k, _)| k == key))
    }

    pub fn num(&self, path: &str) -> f64 {
        match self.at(path) {
            Json::Num(n) => *n,
            _ => panic!("spec: {path} is not a number"),
        }
    }

    pub fn list(&self, path: &str) -> &[Json] {
        match self.at(path) {
            Json::List(l) => l,
            _ => panic!("spec: {path} is not a list"),
        }
    }

    pub fn nums(&self, path: &str) -> Vec<f64> {
        self.list(path)
            .iter()
            .map(|j| match j {
                Json::Num(n) => *n,
                _ => panic!("spec: {path} holds a non-number"),
            })
            .collect()
    }

    pub fn text(&self, path: &str) -> &str {
        match self.at(path) {
            Json::Str(s) => s,
            _ => panic!("spec: {path} is not a string"),
        }
    }
}

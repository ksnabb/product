---
name: idiomatic-rust
description: Use when writing, reviewing, or modifying Rust code - ensures code follows official Rust style guide and community idioms for readability and correctness
---

# Idiomatic Rust

## Overview

Write Rust code that follows the official Rust Style Guide and community patterns. The style guide overrides community patterns when they conflict. The user is learning Rust — prioritize readable, idiomatic code so they learn good habits.

## Quick Reference: Naming

| Item | Convention | Example |
|------|-----------|---------|
| Types, Traits, Enum variants | `UpperCamelCase` | `ConfigBuilder`, `ParseError` |
| Functions, methods, variables | `snake_case` | `load_config`, `is_valid` |
| Constants, statics | `SCREAMING_SNAKE_CASE` | `MAX_RETRIES` |
| Type parameters | Single uppercase | `T`, `U`, `E` |
| Lifetimes | Short lowercase | `'a`, `'de` |
| Acronyms in CamelCase | Capitalize first only | `Uuid`, `HttpClient` (not `UUID`, `HTTPClient`) |

### Method Naming Conventions

| Prefix | Cost | Ownership | Example |
|--------|------|-----------|---------|
| `as_` | Free | `&self` → borrowed ref | `as_bytes()`, `as_str()` |
| `to_` | Expensive | `&self` → new owned | `to_string()`, `to_vec()` |
| `into_` | Variable | `self` → new owned (consumes) | `into_bytes()`, `into_inner()` |

- **Getters:** No `get_` prefix. Use `fn name(&self) -> &str`, `fn name_mut(&mut self) -> &mut String`.
- **Iterators:** `iter()`, `iter_mut()`, `into_iter()`.
- **Reserved words:** Use raw identifier `r#type` or trailing underscore `type_`. Never misspell (`krate`).

## Core Idioms

### 1. Use Borrowed Types for Parameters

Accept the most general borrowed type. This enables implicit coercion and avoids unnecessary indirection.

```rust
// BAD: restricts callers unnecessarily
fn search(query: &String, items: &Vec<String>) -> bool { .. }

// GOOD: accepts &String, &str, string literals, slices, etc.
fn search(query: &str, items: &[String]) -> bool { .. }
```

**Common coercions:** `&String` → `&str`, `&Vec<T>` → `&[T]`, `&Box<T>` → `&T`, `&PathBuf` → `&Path`.

### 2. Use `Self` in Return Types and Constructors

```rust
impl ConfigBuilder {
    // BAD
    fn timeout(mut self, t: u64) -> ConfigBuilder { .. }

    // GOOD
    fn timeout(mut self, t: u64) -> Self { .. }
}
```

### 3. Use Field Shorthand

```rust
// BAD
Config { name: name, timeout: timeout, verbose: verbose }

// GOOD
Config { name, timeout, verbose }
```

### 4. Expression-Oriented Code

Prefer expressions over statements. Rust is expression-oriented — use it.

```rust
// BAD: statement-oriented
let x;
if condition {
    x = 1;
} else {
    x = 0;
}

// GOOD: expression-oriented
let x = if condition { 1 } else { 0 };
```

**No explicit `return` for final expression:**
```rust
// BAD
fn double(x: i32) -> i32 {
    return x * 2;
}

// GOOD
fn double(x: i32) -> i32 {
    x * 2
}
```

### 5. Use Iterators, Not Manual Loops

```rust
// BAD: manual accumulation
let mut results = Vec::new();
for item in items.iter() {
    results.push(item.to_uppercase());
}

// GOOD: iterator chain
let results: Vec<String> = items.iter().map(|s| s.to_uppercase()).collect();
```

### 6. Avoid Unnecessary `.clone()`

Clone is a code smell when used to silence the borrow checker. Restructure ownership instead.

```rust
// BAD: clone to avoid borrow issues
fn build(self) -> Config {
    Config { name: self.name.clone() } // self is consumed — clone is pointless
}

// GOOD: move out of consumed self
fn build(self) -> Config {
    Config { name: self.name }
}
```

**Legitimate clone uses:** `Rc::clone(&rc)`, shared data across threads with `Arc`, or when you genuinely need two independent copies.

### 7. Implement `Default`

```rust
#[derive(Default)]
struct Config {
    name: String,       // defaults to ""
    timeout: u64,       // defaults to 0
    verbose: bool,      // defaults to false
}

// Or manual impl for non-zero defaults:
impl Default for Config {
    fn default() -> Self {
        Self {
            name: String::from("app"),
            timeout: 30,
            verbose: false,
        }
    }
}

// Enables partial initialization:
let config = Config { timeout: 60, ..Default::default() };
```

### 8. Use `format!` for String Building

```rust
// BAD
let msg = "Hello ".to_string() + &name + "!";

// GOOD
let msg = format!("Hello {name}!");
```

### 9. Temporary Mutability

Rebind to drop mutability when setup is complete:

```rust
let mut data = get_vec();
data.sort();
let data = data;  // now immutable
```

### 10. Constructors: `new` and `Default`

```rust
impl Config {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Default::default()
        }
    }
}
```

Implement both `new` (for common construction) and `Default` (for generic contexts).

### 11. Use `?` and Proper Error Types

```rust
// BAD: string errors
fn parse(s: &str) -> Result<Config, String> { .. }

// GOOD: typed errors (manual or with thiserror)
#[derive(Debug)]
enum ConfigError {
    Io(std::io::Error),
    Parse(String),
}

impl std::fmt::Display for ConfigError { .. }
impl std::error::Error for ConfigError { .. }
impl From<std::io::Error> for ConfigError { .. }
```

Use `?` for propagation. Implement `From` for automatic conversion.

### 12. Return Consumed Arg on Error

When a function consumes a value and can fail, return it inside the error:

```rust
pub struct SendError<T>(pub T);

pub fn send(value: String) -> Result<(), SendError<String>> {
    if can_send() { Ok(()) } else { Err(SendError(value)) }
}
```

### 13. Prefer `Option`/`Result` Combinators Over Manual Matching

```rust
// BAD: verbose manual matching
let name = match config.name {
    Some(ref n) => n.to_uppercase(),
    None => "DEFAULT".to_string(),
};

// GOOD: combinator
let name = config.name.as_deref().map(str::to_uppercase).unwrap_or_else(|| "DEFAULT".to_string());

// GOOD: simpler cases
let val = opt.unwrap_or(0);
let val = opt.unwrap_or_default();
let result = opt.ok_or(MyError::Missing)?;
```

Use `if let` / `let-else` when the body has side effects or complex logic. Use combinators for transformations.

### 14. Use `let-else` for Early Returns

```rust
// BAD: nested if-let
fn process(input: Option<&str>) -> Result<String, Error> {
    if let Some(val) = input {
        Ok(val.to_uppercase())
    } else {
        Err(Error::Missing)
    }
}

// GOOD: let-else flattens control flow
fn process(input: Option<&str>) -> Result<String, Error> {
    let Some(val) = input else {
        return Err(Error::Missing);
    };
    Ok(val.to_uppercase())
}
```

## Key Design Patterns

- **Builder:** Use when >3 optional fields. Methods take `self`, return `Self`. Final `build()` returns `Result<T, E>`.
- **Newtype:** `struct Miles(f64);` — zero-cost type safety. Use to distinguish semantically different values.
- **RAII Guards:** Resource cleanup via `Drop`. See `MutexGuard`, `File`.
- **`mem::take` / `mem::replace`:** Transfer ownership out of a `&mut` reference without clone.

## Anti-Patterns to Avoid

| Anti-Pattern | What to Do Instead |
|-------------|-------------------|
| `.clone()` to silence borrow checker | Restructure ownership, use references, or scope borrows |
| `Deref` for inheritance | Use traits, composition, or delegation |
| `#[deny(warnings)]` in library code | Use `#[warn(..)]` — deny breaks downstream on new compiler versions |

## Formatting (Rust Style Guide)

- **4 spaces** indentation (no tabs)
- **100 char** max line width (80 for comments)
- **Block indent** (not visual/alignment indent)
- **Trailing commas** in multi-line lists
- Prefer **line comments** (`//`) over block comments (`/* */`)
- Comments are **complete sentences** (capital letter, period)
- **`use` statements** before `mod` declarations, sorted
- **`where` clauses** on their own line, each bound on its own indented line

```rust
fn process<T>(items: &[T]) -> Result<Vec<String>, Error>
where
    T: Display + Clone,
{
    // Body here.
}
```

## Common Mistakes

| Mistake | Fix |
|---------|-----|
| `assert_eq!(flag, true)` | `assert!(flag)` |
| `assert_eq!(flag, false)` | `assert!(!flag)` |
| `e.to_string()` inside `format!` | Use `{e}` directly — Display is called automatically |
| `for i in 0..vec.len()` then `vec[i]` | `for item in &vec` or `.iter().enumerate()` |
| `if option.is_some() { option.unwrap() }` | `if let Some(val) = option { val }` |
| `match x { true => .., false => .. }` | `if x { .. } else { .. }` |
| Ignoring `#[must_use]` return values | Handle or explicitly ignore with `let _ =` |

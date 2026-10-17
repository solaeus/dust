# Dust

```rust
fn main() {
    let mut alice = Coder {
        name: "Alice",
        favorite_language: "Lua",
    };

    alice.say_hi();
    alice.learn_dust();
    alice.say_hi();
}

struct Coder {
    name: str,
    favorite_language: str,
}

impl Coder {
    fn say_hi(&self) {
        print_line("Hi, I'm {self.name} and I love {self.language}!");
    }

    fn learn_dust(&mut self) {
        self.favorite_language = "Dust";
        
        print_line("{self.name} learned Dust.");
    }
}
```

> [!IMPORTANT]
> 🧪 💡 ⚗️
>
> Dust is still experimental and under active development.

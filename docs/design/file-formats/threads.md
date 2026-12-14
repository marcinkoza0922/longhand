# Threads

```toml
# threads/the-inheritance.toml
id = "the-inheritance"
title = "The Inheritance"
kind = "main"            # main | subplot | arc
color = "thread-1"       # a key in the semantic palette, not a raw color
events = ["the-wedding", "tobin-leaves", "the-letter"]   # in order
provenance = "human"
```

The thread graph is generated from `events` order plus the `leads_to` links on
events.

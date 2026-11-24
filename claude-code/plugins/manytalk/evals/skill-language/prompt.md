---
tags: [mock, skill]
max_turns: 20
timeout_seconds: 600
allowed_tools: [Read, Glob, Grep, Skill]
---

This ManyTalk doit does not compile:

    | total |
    total := 0.
    #(1 2 3) do: [ :each | total := total + each ].
    total

Why not, and what is the fix?

---
tags: [mock, skill]
max_turns: 20
timeout_seconds: 600
allowed_tools: [Read, Glob, Grep, Skill]
---

I am bringing this Pharo class into my ManyTalk project:

    Object subclass: #Registry
        instanceVariableNames: 'entries'
        classVariableNames: 'Default'
        package: 'Shapes'

    Registry class >> default
        ^ Default ifNil: [ Default := self new ]

How should it look in ManyTalk?

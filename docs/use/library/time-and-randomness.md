# Time and randomness

*Library reference.*

What time it is, how long something takes, waiting, and numbers that nobody can predict.

## Time

| Message | Answers |
|---|---|
| `SystemClock wallMillis` | the time of day, in milliseconds after the beginning of 1970 in Greenwich. It may jump, when somebody sets the clock |
| `SystemClock monotonicMillis` | milliseconds from some beginning. They never go backwards: for measuring. On macOS and Linux they stand still while the computer sleeps |
| `SystemClock continuousMicros` | microseconds from the computer's start, its sleep included |
| `SystemClock sleepMillis: 200` | `nil`, after this time. Only the process that asks waits: [futures](futures.md#waiting-for-a-time) |

```smalltalk
| start |
start := SystemClock monotonicMillis.
3000 factorial.
SystemClock monotonicMillis - start
"=> 3, for example"
```

**There are no classes for dates and times of day,** no time zones and no calendar. Keep a moment as its milliseconds, and compute what you show. Year, month
and day in Greenwich come from a number of milliseconds like this:

```smalltalk
| millis days cycle inCycle years inYear month |
millis := 1000000000000.
days := millis // 86400000 + 719468.
cycle := days // 146097.
inCycle := days \\ 146097.
years := inCycle - (inCycle // 1460) + (inCycle // 36524) - (inCycle // 146096) // 365.
inYear := inCycle - (365 * years + (years // 4) - (years // 100)).
month := 5 * inYear + 2 // 153.
{ cycle * 400 + years + (month >= 10 ifTrue: [ 1 ] ifFalse: [ 0 ]).
  month + (month >= 10 ifTrue: [ -9 ] ifFalse: [ 3 ]).
  inYear - (153 * month + 2 // 5) + 1 }
"=> #(2001 9 9)"
```

The hour is `millis // 3600000 \\ 24`, the minute `millis // 60000 \\ 60`.

- In a [transaction](transactions.md#what-is-refused-inside) the clocks are refused. Ask before it.
- Under `manytalk test` with the reference executor, a sleep ends as soon as nothing else can run. So a test that sleeps takes no time.

## Randomness

| Message | Answers |
|---|---|
| `6 atRandom` | a number from 1 to 6 |
| `aList atRandom`, `aList shuffled` | one of its elements; all of them in another order |
| `Random new` | a generator that begins anywhere |
| `Random seed: 42` | one that answers the same numbers in every run, on every computer |
| `aGenerator next` | a `Float` from 0 to below 1 |
| `aGenerator nextInt: 6` | a number from 1 to 6 |
| `aGenerator next: 3` | an `Array` of three `next` |
| `aList atRandom: aGenerator`, `aList shuffledBy: aGenerator`, `6 atRandom: aGenerator` | the same with this generator |

```smalltalk
| dice |
dice := Random seed: 42.
{ dice nextInt: 6. dice nextInt: 6. #(1 2 3 4 5) shuffledBy: dice }
"=> #(1 2 #(2 4 1 5 3))"
```

- Without a generator of your own you use that of your process, `Random default`. Each process has one, so nobody waits for another.
- A generator belongs to the process that has made it. Give a child a number as a seed, not the generator.
- `manytalk test` seeds the generator of each test from the run's seed. So a failure repeats with `--seed`. What a test's children draw doesn't repeat, unless
  each gets a seed.
- `Random new`, and the first draw of a process without a generator of its own, are refused in a transaction. Make the generator before it, or give it
  a seed.

**Not for secrets.** Whoever sees some numbers of a `Random` can compute the rest. For a key or a password take what the system has:

```smalltalk
(SystemEntropy bytes: 16) size
"=> 16"
```

`SystemEntropy bytes:` answers a `ByteArray`, at most 65536 bytes at a time. [`Hex encode:`](text-and-streams.md#text-and-bytes) makes text of it.

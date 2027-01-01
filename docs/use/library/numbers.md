# Numbers

*Library reference. How each kind is written: [literals](../language/source-text.md#literals). When two numbers are equal:
[Value classes](../language/values.md#numbers).*

Whole numbers of any size, fractions, decimal numbers, and floating point. All are values, so they go everywhere.

```smalltalk
{ 2 raisedTo: 100. 1/3 + (1/6). 0.1s2 * 3. 0.1 * 3 }
"=> #(1267650600228229401496703205376 (1/2) 0.30s2 0.30000000000000004)"
```

## The four kinds

| Kind | Exact? | Take it for |
|---|---|---|
| `Integer` | yes, and as large as you like | counting |
| `Fraction` | yes | what a division of integers answers if it doesn't come out even: `7 / 2` |
| `ScaledDecimal`: `1.50s2` | yes, and it prints a fixed number of digits | money |
| `Float`: `1.5` | no: 64 bits, about 16 digits | measuring, and mathematical functions |

An integer up to `SmallInteger maxVal`, which is 4611686018427387903, is a `SmallInteger`, a larger one a `LargeInteger`. Nothing else depends on it. Ask
`isInteger`, not for the class.

When two kinds meet, the answer has the later one in this table. So one `Float` makes a whole sum inexact:

```smalltalk
{ 3 + (1/2). (1/2) + 1.5s2. 1.5s2 + 0.25. 6 / 3 }
"=> #((7/2) 2.00s2 1.75 2)"
```

With something that is no number it is an error, a `MessageNotUnderstood`:

```smalltalk
3 + 'a'
"=> MessageNotUnderstood: + takes a number, not a String"
```

## Calculating

| Message | Answers |
|---|---|
| `+`, `-`, `*`, `/` | `/` of two integers is exact: an integer or a fraction |
| `7 // 2`, `7 \\ 2` | the quotient, rounded down, and what remains |
| `7 quo: 2`, `7 rem: 2` | the same, rounded towards zero. It differs for negative numbers |
| `2 raisedTo: 10`, `2 ** 10` | the power |
| `abs`, `negated`, `sign`, `squared`, `reciprocal` | |
| `max:`, `min:`, `between: 1 and: 10` | |
| `gcd:`, `lcm:`, `factorial`, `isPrime`, `even`, `odd` | integers |
| `7 raisedTo: 100 modulo: 13` | a power's remainder, without the large number between |
| `bitAnd:`, `bitOr:`, `bitXor:`, `bitShift:`, `<<`, `>>`, `bitAt:`, `highBit` | integers, in two's complement |
| `sqrt`, `ln`, `log`, `log: 2`, `exp` | a `Float`, from every number |
| `sin`, `cos`, `tan`, `arcSin`, `arcCos`, `arcTan` | a `Float`, from a `Float` alone: `2 asFloat sin`. Angles are in radians; `degreesToRadians` converts |

ManyTalk calculates with two numbers of the usual size itself, without a send. That holds for `+`, `-`, `*`, `/`, `=`, `~=`, `<`, `<=`, `>` and `>=` on
`Integer`s and `Float`s. If you change `Integer >> +` or `Float >> +` as an experiment, `3 + 4` and `1.5 + 2` don't ask your method. `3 perform: #+ with: 4` does.

```smalltalk
{ -7 // 2. -7 \\ 2. -7 quo: 2. -7 rem: 2 }
"=> #(-4 1 -3 -1)"
```

```smalltalk
{ 20 gcd: 12. 7 raisedTo: 100 modulo: 13. 5 bitAnd: 3. 1 << 70 >> 69. 255 highBit. 1024 log: 2. 3 asFloat sin < 1. 17 isPrime }
"=> #(4 9 1 2 8 10.0 true true)"
```

There is no overflow. `1000 factorial` has 2568 digits, and nothing has to be done for it.

**Dividing by zero** is an error only for the exact kinds. A `Float` answers infinity, and functions answer `NaN`, *not a number*, where there is no
answer:

```smalltalk
{ 1.0 / 0. 0 ln. -4 sqrt }
"=> #(Infinity -Infinity NaN)"
```

```smalltalk
1 / 0
"=> division by zero"
```

`isNaN`, `isInfinite` and `isFinite` ask for it.

**A `Float` has two zeros.** `0.0 negated` is `-0.0`. They are equal, and each has the `sign` 0. Only what a division by them answers, and what is printed, tells them
apart, and `isNegativeZero`:

```smalltalk
{ -0.0 = 0.0. 1 / -0.0. -0.0 abs }
"=> #(true -Infinity 0.0)"
```

**A power with a `Float` in it goes through logarithms,** so it may be off in the last digits. Use an integer as the exponent, and `sqrt` for the root:

```smalltalk
{ 2 raisedTo: 3. 2 raisedTo: 3.0. 2 sqrt. 2 raisedTo: 0.5 }
"=> #(8 7.999999999999998 1.4142135623730951 1.414213562373095)"
```

## Rounding

| Message | `3.7` | `-3.7` | `2.5` |
|---|---|---|---|
| `truncated`, `asInteger` | 3 | -3 | 2 |
| `rounded` | 4 | -4 | 3 |
| `floor` | 3 | -4 | 2 |
| `ceiling` | 4 | -3 | 3 |

```smalltalk
#(3.7 -3.7 2.5) collect: [ :each | { each truncated. each rounded. each floor. each ceiling } ]
"=> #(#(3 4 3 4) #(-3 -4 -4 -3) #(2 3 2 3))"
```

`rounded` goes away from zero if the number lies in the middle. All four answer integers. `roundTo:` and `truncateTo:` go to a multiple of their
argument:

```smalltalk
{ 17 roundTo: 5. 2.675s3 roundTo: 0.01s2. 0.1 * 3 roundTo: 0.1 }
"=> #(15 2.68s2 0.30000000000000004)"
```

The last shows that a `Float` can't be rounded to tenths, for 0.1 is no `Float`. To show fewer digits, print fewer.

## Printing

| Message | Answers |
|---|---|
| `printString` | the number as it is written in code: `1/3` is `'(1/3)'`, `1.5s2` is `'1.50s2'` |
| `printShowingDecimalPlaces: 2` | rounded, with so many digits: for people |
| `255 printString: 16` | in another base, up to 36: `'FF'`. `hex` does the same, and `printStringRadix: 16` answers `'16rFF'` |
| `7 printPaddedWith: $0 to: 3` | `'007'` |

```smalltalk
{ (2/3) printShowingDecimalPlaces: 2. 1234.5 printShowingDecimalPlaces: 2. 255 printString: 16. 255 printStringRadix: 16. 7 printPaddedWith: $0 to: 3 }
"=> #('0.67' '1234.50' 'FF' '16rFF' '007')"
```

A `Float` prints the shortest text that leads back to the same number. It is still the number that its 64 bits stand for, and that may be a bit
less than it looks:

```smalltalk
{ 2.675 printShowingDecimalPlaces: 2. 2.675s3 printShowingDecimalPlaces: 2 }
"=> #('2.67' '2.68')"
```

There is no thousands separator.

## Reading

| Message | Answers |
|---|---|
| `'42' asInteger` | an integer, or `nil` |
| `'3.5' asNumber` | a number of any kind, as it is written in code, or `nil` |
| `Number readFrom: '42'` | the same, but an error in place of `nil` |

**They read as far as they can, and leave the rest without a word.** If the text comes from a user, check it first:

```smalltalk
{ '42abc' asInteger. '1/3' asNumber. 'abc' asInteger. '' asNumber }
"=> #(42 1 nil nil)"
```

```smalltalk
| text |
text := '42abc'.
(text notEmpty and: [ text allSatisfy: [ :each | each isDigit ] ]) ifTrue: [ text asInteger ]
"=> nil"
```

`'1,5' asNumber` is 1, for the comma ends it.

## Converting

`asInteger`, `asFloat`, `asFraction` and `asScaledDecimal: 2` turn one kind into another.

```smalltalk
{ (1/3) asFloat. 0.5 asFraction. 0.1 asFraction. (2/3) asScaledDecimal: 2 }
"=> #(0.3333333333333333 (1/2) (3602879701896397/36028797018963968) 0.67s2)"
```

- `0.1 asFraction` shows what 0.1 is in truth.
- A `ScaledDecimal` keeps the exact number, and the digits are only how it prints: `(1 / 3s2) * 3` is `1.00s2`.
- `asFloat` of an integer with more than 15 digits may change it. Comparing doesn't: `9007199254740993 = 9007199254740993 asFloat` is false.
- `asInteger` of an infinity or of `NaN` is an error.

## Money

Take a `ScaledDecimal`, and round where the law or the contract says so:

```smalltalk
| net tax |
net := 19.99s2.
tax := net * 0.19s2 roundTo: 0.01s2.
{ tax. net + tax }
"=> #(3.80s2 23.79s2)"
```

An amount with its currency is [a value class of your own](../language/values.md).

## If you come from Pharo

| In Pharo | Here |
|---|---|
| `1.0 / 0` and `-4 sqrt` are errors | `Infinity` and `NaN` |
| `Float nan = Float nan` is false | true. `ieeeEquals:` says false |
| `4 sqrt` is 2 | 2.0 |
| `1 sin`, `2 arcTan` | `1 asFloat sin` |
| `1.5s2 * 1.5s2` is `2.2500s4` | `2.25s2`: it prints the digits of the operand that has more |
| `255 hex` is `'16rFF'` | `'FF'` |
| `'abc' asNumber` is an error | `nil` |
| `' 42' asInteger` and `'+42' asInteger` are 42 | `nil`. `' 42' asNumber` is 42 |

```smalltalk
{ 4 sqrt. 1.5s2 * 1.5s2. 255 hex. 'abc' asNumber. ' 42' asInteger. ' 42' asNumber. Float nan = Float nan }
"=> #(2.0 2.25s2 'FF' nil nil 42 true)"
```

**See also:** [Randomness](time-and-randomness.md#randomness), [Collections](collections.md)

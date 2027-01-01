# Text and streams

*Library reference. How strings, symbols and characters are written, and why a string can't be changed:
[Source text](../language/source-text.md#text).*

Strings, putting them together and taking them apart, streams, bytes, and JSON.

```smalltalk
| builder |
builder := StringBuilder new.
#('pen' 'ink') do: [ :each | builder nextPutAll: each capitalized ] separatedBy: [ builder nextPutAll: ', ' ].
builder contents
"=> 'Pen, Ink'"
```

## Strings

A `String` is a sequence of characters, so it understands what [every list](collections.md#what-all-of-them-understand) does. It adds:

| Message | Answers |
|---|---|
| `'pen' , 'cil'` | both joined. What is no string becomes one with `printString` or `asString` first |
| `'a b c' substrings` | the words: `#('a' 'b' 'c')` |
| `'a,b;c' substrings: ',;'` | the parts between any of these characters. Empty parts are left out |
| `'a,,b' tokensBasedOn: $,` | the parts between this character, the empty ones too: `#('a' '' 'b')` |
| `aText lines` | the lines |
| `', ' join: #('a' 'b')` | `'a, b'` |
| `'{1} of {2}' format: { 3. 5 }` | `'3 of 5'` |
| `trimmed` | without spaces at either end |
| `includesSubstring: 'en'`, `beginsWith: 'pe'`, `endsWith: 'n'` | |
| `indexOfSubstring: 'en'` | a place, or 0 |
| `copyReplaceAll: 'old' with: 'new'` | every one replaced |
| `copyUpTo: $=`, `copyAfter: $=` | the part before, or behind, the first `=` |
| `asUppercase`, `asLowercase`, `capitalized` | with another case, [for the letters of every script](#letters-beyond-a-to-z) |
| `padLeftTo: 5` | with spaces before it, up to this length |
| `'a*c' match: 'abbc'` | whether the text fits the pattern: `*` stands for anything, `#` for one character, and capitals don't count |
| `asInteger`, `asNumber` | [a number, or `nil`](numbers.md#reading) |
| `asSymbol` | |

```smalltalk
{ 'a,,b' substrings: ','. 'a,,b' tokensBasedOn: $,. 'name = Ada' copyAfter: $=. ('name = Ada' copyAfter: $=) trimmed }
"=> #(#('a' 'b') #('a' '' 'b') ' Ada' 'Ada')"
```

```smalltalk
{ ', ' join: #('pen' 'ink'). '{1} of {2}' format: { 3. 5 }. 'pencil' indexOfSubstring: 'cil'. 'pencil' copyReplaceAll: 'pen' with: 'sten'.
  '7' padLeftTo: 3. 'report-3.txt' match: 'x'. 'report-#.*' match: 'Report-3.txt' }
"=> #('pen, ink' '3 of 5' 4 'stencil' '  7' false true)"
```

`printString` answers a text as you would write it in code, with quotes. `displayString` answers it as it is for people:

```smalltalk
{ 'it''s' printString size. 'it''s' displayString size. #pen displayString }
"=> #(7 4 'pen')"
```

A number is no text, and nothing makes one of it unasked. `printString` does:

```smalltalk
'pen' , 3
"=> InvalidArgument: #, takes a String, not a SmallInteger: send it printString first"
```

## Comparing

`=` compares character for character, and `'pen' = #pen` is false. `sameAs:` takes [capitals and small letters](#letters-beyond-a-to-z) for the same. `<`, `<=` and so on, and
`sorted`, go by the code points of the characters. So capitals come before small letters, and letters with accents behind `z`:

```smalltalk
{ #('pen' 'Ink' 'été' 'zoo') sorted. 'pen' sameAs: 'PEN' }
"=> #(#('Ink' 'pen' 'zoo' 'été') true)"
```

To leave capitals out of the order, compare `asLowercase`. There is no order for a language, as a dictionary on paper has it.

## Letters beyond A to Z

A string holds any character of Unicode, and `size` counts them, not their bytes. `isLetter`, `isUppercase` and `isLowercase` know the letters of every
script, and `asUppercase` and `asLowercase` change them:

```smalltalk
{ 'été' size. 'été' asUppercase. 'Жук' asLowercase. $é isLetter. $中 isLetter. 'été' sameAs: 'ÉTÉ' }
"=> #(3 'ÉTÉ' 'жук' true true true)"
```

**There is one rule for everybody, that of Unicode without a language:**

| | Answers | |
|---|---|---|
| `'Straße' asUppercase` | `'STRASSE'` | a text may become longer |
| `$ß asUppercase` | `$ß` | a character answers one character, and itself if its capital has two |
| `'title' asUppercase` | `'TITLE'` | `i` and `I` belong together, in a Turkish text too |
| `'ΟΔΟΣ' asLowercase` | `'οδος'` | a sigma at the end of a word is the one that stands there |
| `'Straße' sameAs: 'STRASSE'` | `true` | both are the same in small letters and then in capitals |
| `'ı' sameAs: 'i'` | `true` | both have the capital `I`. In Turkish they are two letters, but no language's rule is applied |
| `'ß' match: 'SS'` | `false` | `match:` goes character by character |

- `isDigit` is true for 0 to 9 alone, and `isVowel` for a, e, i, o, u and their capitals. `isAlphaNumeric` means a letter or one of these digits.
- A letter with an accent can be one character or two, the letter and the accent behind it. The two texts look the same and aren't equal, for
  `sameAs:` neither. Nothing turns one into the other.
- **Where only A to Z are allowed,** as in a name for a file or a protocol, ask for that too: `each codePoint < 128 and: [ each isLetter ]`. And don't
  compare the words of a protocol with `sameAs:` or `asLowercase`. The sign for Kelvin, a letter of its own, becomes an ordinary `k`.
- Unicode gets new letters from time to time. `RuntimeDiagnostics unicodeVersion` says which version your ManyTalk knows.

## Text and bytes

Outside the image there are only bytes. `utf8Encoded` and `utf8Decoded` lead there and back:

```smalltalk
{ 'é' utf8Encoded. 'é' utf8Encoded utf8Decoded. 'é' size. 'é' utf8Encoded size }
"=> #(#[195 169] 'é' 1 2)"
```

- `asByteArray` of a string, and `asString` of bytes, do the same.
- Bytes that are no UTF-8 become the character `�`, without an error. So a picture that is read as text can't be saved again. `�` also stands for
  the characters that UTF-8 has no form for, from `Character value: 16rD800` to `16rDFFF`.
- A `ByteArray` is a value. A `ByteBuffer` can be changed: `ByteBuffer new: 100`, `at:put:`, `replaceFrom:to:with:startingAt:`, and `asByteArray` when
  it is ready.
- `Base64 encode:` and `decode:`, and `Hex encode:`, take and answer bytes as text. `Sha384 digest:` and `hexDigest:` answer a checksum. All of them
  want bytes, and refuse a string: `Base64 encode: 'text' utf8Encoded`.

```smalltalk
{ Base64 encode: 'pen' utf8Encoded. (Base64 decode: 'cGVu') utf8Decoded. Hex encode: #[255 1] }
"=> #('cGVu' 'pen' 'ff01')"
```

## Writing

A `StringBuilder` is the stream for text. `WriteStream on: String new`, as other Smalltalks have it, answers one as well, and so does
`String streamContents: [ :out | … ]`.

| Message | Writes |
|---|---|
| `nextPutAll: 'pen'`, `nextPut: $p` | a text, a character |
| `print: 3` | its `printString` |
| `display: anObject`, `<< anObject` | its `displayString` |
| `cr`, `lf`, `tab`, `space`, `tab: 2`, `space: 4` | both `cr` and `lf` end a line |
| `nextPutAll: '-' times: 20` | the text so many times |
| `contents` | answers what has been written. You can go on writing |
| `reset` | forgets everything |

```smalltalk
String streamContents: [ :out |
    (1 to: 3) do: [ :i | out print: i ] separatedBy: [ out nextPutAll: ' + ' ] ]
"=> '1 + 2 + 3'"
```

For a long text a builder is much faster than many `,`, for each of them copies everything before it.

`WriteStream on: Array new` collects other objects, and `WriteStream on: (ByteBuffer new: 0)` bytes. On a `ByteArray`, a value, nothing can be
written, and it is refused. `Transcript` understands the same messages and
shows the text at once; [in a transaction](transactions.md#what-is-refused-inside) at its end.

## Reading

`aCollection readStream`, or `ReadStream on: aCollection`, reads a text or any list from its beginning to its end:

| Message | Answers |
|---|---|
| `next` | the next element, and goes on. At the end `nil` |
| `next: 3` | the next three, or fewer, if there are no more |
| `peek`, `peekFor: $-` | the next one without going on; whether it is this one, and only then it goes on |
| `upTo: $,`, `upToAll: ', '` | everything before it, and goes on behind it |
| `upToEnd`, `nextLine` | the rest; the next line, or `nil` at the end |
| `skip: 2`, `skipSeparators`, `skipTo: $,` | goes on without an answer |
| `atEnd`, `position`, `reset` | |
| `do:`, `select:`, `collect:` | `select:` and `collect:` answer a stream that reads on demand |

```smalltalk
| line |
line := 'color = light blue' readStream.
{ line upToAll: ' = '. line upToEnd. line atEnd. line next }
"=> #('color' 'light blue' true nil)"
```

```smalltalk
| signs |
signs := '-12;rest' readStream.
{ signs peekFor: $-. signs next: 2. signs peek. signs skip: 1; upToEnd. ('pencil' readStream select: [ :each | each isVowel ]) upToEnd }
"=> #(true '12' $; 'rest' 'ei')"
```

The end is no error, neither for `next` nor for `next: 3`. So ask `atEnd` where a missing rest matters. `ReadWriteStream on: String new` writes first, and
after `reset` it reads.

To give your own class a text, write `printOn:`. `printString`, `print:` and the tools go by it:

```smalltalk
Class {
	#name : #Parcel,
	#superclass : #IdentityObject,
	#category : 'Office'
}
```

```smalltalk method Parcel
printOn: aStream
	super printOn: aStream.
	aStream nextPutAll: ' of 3 kg'
```

```smalltalk
{ Parcel new printString. Parcel new displayString }
"=> #('a Parcel of 3 kg' 'a Parcel of 3 kg')"
```

## JSON

| Message | Answers |
|---|---|
| `Json parse: aString` | what the text stands for |
| `Json render: anObject` | the text |

```smalltalk
| order |
order := Json parse: '{ "item": "pen", "count": 3, "colors": [ "blue", null ] }'.
{ order at: 'item'. order at: 'count'. order at: 'colors' }
"=> #('pen' 3 #('blue' nil))"
```

| JSON | ManyTalk |
|---|---|
| an object | a `Dictionary` whose keys are strings, not symbols |
| an array | an `Array` |
| a number | an `Integer`, or a `Float` if it has a point or an exponent |
| `true`, `false`, `null` | `true`, `false`, `nil` |

Back again, symbols become strings, and every kind of list an array. **What JSON doesn't know becomes its `printString`,** without an error, and that
is rarely what you want: a `Fraction`, a `ScaledDecimal`, an `Interval`, an object of your own. Turn them into numbers, lists or dictionaries first:

```smalltalk
{ Json render: { #count -> 3 } asDictionary. Json render: 1.50s2. Json render: 1.50s2 asFloat. Json render: (1 to: 3). Json render: (1 to: 3) asArray }
"=> #('{""count"":3}' '""1.50s2""' '1.5' '""(1 to: 3)""' '[1,2,3]')"
```

- A text that is no JSON is an `Error`. It says at which byte, counted from 1. A letter beyond A to Z takes several.
- A number that is too large for a `Float`, such as `1e999`, is read as `Infinity`, without an error.
- An infinity and `NaN` are written as `null`, for JSON has no form for them.
- If a name stands twice in an object, the last one counts.
- The order of a dictionary's names is not that of the text.
- At most 1024 arrays and objects can stand one in another. `Json parse: aText maxDigits: 100` keeps somebody else's text from costing time with
  endless numbers: a longer one is an `Error`.

```smalltalk
Json parse: '{ "count": }'
"=> Error: unexpected character in JSON text, at byte 12"
```

## If you come from Pharo

| In Pharo | Here |
|---|---|
| `'pen' = #pen` is true | false |
| `'ß' asUppercase` is `'ẞ'`, and `'ΟΔΟΣ' asLowercase` ends with `σ` | [`'SS'`, and `ς`](#letters-beyond-a-to-z) |
| `$٣ isDigit` is true, and for the digits of other scripts | false |
| `'pen' copy at: 1 put: $x` | a string can't be changed: `copyReplaceAll:with:`, or a `StringBuilder` |
| `'a,b' splitOn: ','` | `tokensBasedOn: $,` |
| `findString:`, `indexOfSubCollection:` | `indexOfSubstring:` |
| `trim` | `trimmed` |
| `'7' padLeftTo: 3 with: $0` | `7 printPaddedWith: $0 to: 3` |
| `$a displayString` is `'$a'` | `'a'` |
| `#[255] utf8Decoded` is an error | `'�'` |
| `WriteStream on: ByteArray new` | `WriteStream on: (ByteBuffer new: 0)`, and `contents asByteArray` |
| `'pen' readStream size` | there is none: `contents size` |
| `contractTo:`, `repeat:`, `asCamelCase`, `isAllSeparators`, `streamContents:limitedTo:` | not there |

```smalltalk
{ 'pen' = #pen. 'a,,b' tokensBasedOn: $,. 'pencil' indexOfSubstring: 'cil'. $a displayString. 'pen' readStream contents size }
"=> #(false #('a' '' 'b') 4 'a' 3)"
```

**See also:** [Collections](collections.md), [Numbers](numbers.md), [Files and network](files-and-network.md)

# Example 19 — Descriptive conversion retaining a domain tag without pretending to preserve the original exception

Spec: §33.6 item 19, §18.3, §19.7–19.8, §19.11.2, §19.11.7. Executable form:
`corpus/Examples-ProgrammingModel/Example19DescriptiveDomainTag.class.st` (matrix row E-33.6-19),
with the fixtures `ExampleCardGateway`, `ExamplePaymentDeclined` and `ExampleLegacyDeclined`. Run
it with `manytalk test --filter Example19`.

## A module that does not export its exception class

A checkout records the order and charges the card, in one transaction. The card gateway declines
with the payment module's own exception, which carries the processor's decline code and its
response, a long text. The module does not want its class to travel, so its schema asks for
**descriptive delivery** under a domain tag (§19.11.7):

```smalltalk
ExamplePaymentDeclined
    #escapeSchema : { #tag : #PaymentDeclined, #delivery : #descriptive,
        #fields : { #messageText : #immutableText, #code : #scalar, #detail : #immutableText },
        #omitting : { #signalContext : nil } }
```

## What the caller receives

```smalltalk
failure := [ [ Transaction atomic: [
        orders add: #order42.
        ExampleCardGateway charge: (ExampleMoney amount: 900 currency: 'CHF') to: #card7 ] ]
    on: ExamplePaymentDeclined do: [ :e | e return: nil ] ]      "never runs"
        on: TransactionFailure do: [ :e | e return: e ].

failure class.              "TransactionFailure"
failure tag.                "#PaymentDeclined"
failure isDescriptive.      "true"
failure reason.             "#descriptive"
failure origin.             "#error"
failure messageText.        "#PaymentDeclined"
failure description messageText.                "'insufficient credit'"
failure description fieldAt: #code ifAbsent: [ nil ].   "51"
failure description isTruncated.                "true: the response kept its first 4096 bytes"
orders isEmpty.             "true: the abort removed the order"
```

The failure keeps what the module chose to publish, converted by the runtime's own fixed
vocabulary and marked for what it is (§19.11.7: "truncation, omission, or conversion must be
represented explicitly"):

- the **domain tag**, `#PaymentDeclined`;
- the **decline code**, a scalar;
- the **message** and the **response** as immutable text — the response a bounded prefix, with
  `isTruncated` set, never claimed complete.

And it does not pretend to be what it is not:

- it is a `TransactionFailure`, the standardized failure of §19.8, not an instance of
  `ExamplePaymentDeclined`, so no `on: ExamplePaymentDeclined do:` handler runs (§19.11.7:
  descriptive delivery "does not masquerade as an instance of the original application exception
  class");
- its `messageText` is the tag's name; the original message is the description's;
- it cannot be resumed — `resume:` signals `TransactionBoundaryError` (§18.3);
- it is an `Error` (its `origin` is `#error`), so `on: Error do:` around `atomic:` sees the abort,
  and left unhandled it ends the process as the original would have.

## Recognising the tag

Code outside the module recognises the decline by the tag, through the description, without the
module's class:

```smalltalk
ExamplePaymentDeclined class >> isDeclined: aTransactionFailure [
    ^ aTransactionFailure description notNil
        and: [ aTransactionFailure description schema == (ExceptionEscapeSchema for: self) ]
]
```

The tag is the schema object, a protected nominal identity (§19.11.2), not the Symbol. Another
module's `ExampleLegacyDeclined` declares the tag name `#PaymentDeclined` as well; its failure
answers the same `tag` Symbol, but its description carries its own schema, and `isDeclined:` tells
them apart: "two independently established schemas do not acquire the same tag merely because
their declared names match".

## Why this matters

Typed reconstruction (example 16) makes an exception class part of a module's interface.
Descriptive delivery is the alternative when it should not be: the module publishes a tag and a
few converted fields, callers can still tell its failures from every other one, and the receiving
domain never holds anything that claims to be the original exception — a copy that looks faithful
but is not would be worse than an honest description.

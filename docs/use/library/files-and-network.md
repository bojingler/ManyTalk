# Files and network

*Library reference. The options of the command line: [`manytalk run`](../cli.md#run).*

An image can touch nothing of the computer that it runs on, unless whoever starts it allows that. So a program from somebody else can't read your files.
What is there is made for a program that runs on its own, on a server for instance, and is small.

| A program wants to | Start it with | It uses |
|---|---|---|
| keep files of its own | `manytalk run --data-dir <dir>` | [`SystemData`](#files) |
| be reached by other programs on this computer | nothing | [`NetListener`](#connections) |
| reach another program on this computer | `manytalk run --connect <port>` | [`NetSocket`](#connections) |
| do so from or to another computer | `--listen <address>:<port>`, `--connect <address>:<port>` | the same, with TLS |

**There is no access to files elsewhere,** nor to the standard input, the environment or other programs. `Transcript show:` writes to the standard output.

## Files

`--data-dir` names one directory, and everything happens in it. It is made if it isn't there.

```smalltalk
Project {
	#name : 'Office',
	#sources : 'src'
}
```

```smalltalk
Class {
	#name : #Diary,
	#superclass : #IdentityObject,
	#category : 'Office'
}
```

```smalltalk method Diary class
add: aString
	SystemData append: 'diary.txt' bytes: (aString , String lf) utf8Encoded sync: true
```

```smalltalk method Diary class
lines
	| size |
	size := SystemData sizeOf: 'diary.txt'.
	^ size
		ifNil: [ #() ]
		ifNotNil: [ (SystemData read: 'diary.txt' from: 0 count: size) utf8Decoded lines ]
```

```console
$ ./manytalk run --project ../office --data-dir ../diary --eval "Diary add: 'ink bought'; lines"
manytalk run: built ../office/build/Office.mtimage from …
#('ink bought')
$ ./manytalk run --project ../office --data-dir ../diary --eval "Diary add: 'pen lost'; lines"
manytalk run: built ../office/build/Office.mtimage from …
#('ink bought' 'pen lost')
```

| Message to `SystemData` | |
|---|---|
| `read: 'a.txt' from: 0 count: 100` | a `ByteArray` with so many bytes, or fewer at the end. Counting begins at 0 here. At most 16 MiB at once |
| `sizeOf: 'a.txt'` | the number of bytes, or `nil` if there is no such file |
| `append: 'a.txt' bytes: … sync: true` | writes at the end, and answers the new size. With `sync: true` it waits until the disk has it |
| `replace: 'a.txt' bytes: …` | a new content for the whole file. After a power failure it has the old one or the new one, never half of each |
| `truncate: 'a.txt' to: 100` | cuts off the end |
| `delete: 'a.txt'` | answers whether there was one |
| `list: 'letters'`, `list: ''` | what is in a directory, as `name -> whether it is a directory` |
| `isGranted` | whether there is a data directory |

- A file's name has up to four parts with `/` between them: `'letters/january.txt'`. Each has up to 128 letters from A to Z, digits, and `.`, `_`, `-`. The
  directories in it are made by themselves. `..` isn't possible.
- Bytes go in and out, and [`utf8Encoded` and `utf8Decoded`](text-and-streams.md#text-and-bytes) lead from and to text. A `String` is taken as well, and
  written as UTF-8.
- One running program has the directory for itself. A second one with the same `--data-dir` doesn't start.
- Under `manytalk test` every run has an empty directory of its own. In the workspace there is none:

```smalltalk
SystemData sizeOf: 'diary.txt'
"=> SystemDataError: cannot size 'diary.txt' in the data directory: none is granted …"
```

Files can't be undone, so a [transaction](transactions.md#what-is-refused-inside) refuses them.

## Connections

A connection carries bytes in both directions, over TCP. One side listens at a port, and the other connects to it:

```smalltalk
| listener port client connection |
listener := NetListener on: 0.
port := listener port.
client := [
    | socket answer |
    socket := NetSocket connectToPort: port timeoutMillis: 1000.
    socket write: 'ping' utf8Encoded.
    answer := (socket next: 4 timeout: 1000) utf8Decoded.
    socket close.
    answer ] future.
connection := listener accept.
connection write: (connection next: 4 timeout: 1000).
connection close.
listener close.
client value
"=> 'ping'"
```

| Message | |
|---|---|
| `NetListener on: 7400` | listens at this port of this computer, for programs on it alone. Port 0 takes a free one, and `port` says which |
| `aListener accept`, `acceptTimeout: 500` | waits for a connection, and answers a `NetSocket`; after the time without one `nil` |
| `NetSocket connectToPort: 7400 timeoutMillis: 1000` | connects, or answers `nil` if nobody listens there |
| `aSocket write: bytes` | sends all of them. If the other side takes nothing for 30 seconds, that is an error |
| `aSocket next: 4 timeout: 1000` | exactly so many bytes, as a `ByteArray`. `nil` in place of the time waits as long as it takes |
| `aSocket poll: 100` | whether something has come, or the other side has closed |
| `aSocket hasClosedWithin: 0` | whether the other side has closed. What has come until then is thrown away |
| `close` | always needed: put it into an `ensure:` |

- If the time runs out, or the other side closes too early, the error is `NetError`.
- Both sides have to take part. If one process holds both ends, as in a small test, a `write:` may wait for an end that nobody reads. A connection with `secureAs:` needs
  both ends already for its first byte. Give each end a process of its own, as above.
- The process that has made or accepted a connection is the only one that can use it. Waiting stops only this process.
- Without `--connect` a program connects only to its own listeners.
- Beyond this computer nothing goes out unprotected: `aSocket secureAs:` comes first. It keeps strangers from reading, and doesn't say who the other side is.
  [Beyond loopback](../cli.md#beyond-loopback) has the details, and the computer's address is a number: names aren't looked up.

**There is no client for HTTP,** and no server that is made for programs. ManyTalk has one for its own [tools](../web-tools.md), and what it is made of stands in the
package `Web-Server`. To be useful to others, a program speaks a small protocol of its own, such as a line of [JSON](text-and-streams.md#json).

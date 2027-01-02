# Packages and files

*Use. A page of [the language](../language.md). Learn it first:
[10. Your own application, with tests](../../learn/10-your-own-application.md). The commands that work with a project:
[the command line](../cli.md#application-projects).*

A package is a folder with classes that belong together. In the browser you meet it in the first list, and in a project as files. Under
`manytalk serve --project` every **Save** writes the file.

```text
shop/
    project.st                    the project: its name, and where the packages are
    src/Shop/package.st           a package: its comment, and what it needs
    src/Shop/Order.class.st       a class with its methods
    src/Shop/Integer.extension.st methods that this package gives to a class of another one
    src/Shop-Tests/package.st     a second package
```

Folder, file and header have the same name: the class `Order` of the package `Shop` stands in `src/Shop/Order.class.st`. A comment before the
header, in double quotes, belongs to what the file is about.

## What a project says

`project.st` holds a header alone:

```smalltalk
Project {
	#name : 'Shop',
	#sources : 'src',
	#run : 'Order demo'
}
```

| Key | What it says | If it is missing |
|---|---|---|
| `#name` | the project's name, and that of its image, `build/Shop.mtimage` | an error |
| `#sources` | the folder with the packages | `src` |
| `#run` | the expression that `manytalk run --project shop` evaluates: [what a project runs](../cli.md#what-a-project-runs) | `run` needs `--eval` |
| `#comment` | the project's comment, if it doesn't stand before the header | none |

`manytalk new shop` [makes such a folder](../cli.md#a-new-project).

## What a package says

`src/Shop/package.st`:

```smalltalk src/Shop/package.st
"What the shop sells, and for how much."
Package {
	#name : #Shop,
	#requires : [ #'Kernel-Objects', #'Kernel-Collections' ]
}
```

| Key | What it says | If it is missing |
|---|---|---|
| `#name` | the package's name, the same as the folder's: the letters A to Z, digits, `-` and `_` | an error |
| `#requires` | the packages that are loaded before this one: those of the superclasses, and of classes that an `initialize` uses | none |
| `#temporaries`, `#classVariables` | `#immutable` or `#classic`: see [below](#settings-for-classic-code) | `#immutable` |
| `#globals` | names of globals: `[ #Till ]` makes one that holds `nil` | none |
| `#comment` | the package's comment, if it doesn't stand before the header | none |

Names with a hyphen stand in quotes: `#'Shop-Tests'`. The kernel's packages have the names that the browser shows, and a test needs `#SUnit`.

```smalltalk src/Shop/package.st
Package {
	#name : #Shop,
	#requires : [ #Kitchen ]
}
"=> src/Shop/package.st: package Shop requires Kitchen, which is not in the corpus"
```

A package is no space for names: a class has one name in the whole image, whatever its package. Two packages can't require each other.

## A class file

The comment, the header, and then the methods, each in square brackets behind the class's name. `src/Shop/Order.class.st`:

```smalltalk src/Shop/Order.class.st
"An order of some pieces of one thing."
Class {
	#name : #Order,
	#superclass : #IdentityObject,
	#instVars : [ 'pieces' ],
	#category : 'Shop'
}

{ #category : #'instance creation' }
Order class >> pieces: aNumber [
	^ self new setPieces: aNumber
]

{ #category : #initialization }
Order >> setPieces: aNumber [
	pieces := aNumber
]

{ #category : #accessing }
Order >> pieces [
	^ pieces
]
```

```smalltalk
(Order pieces: 3) pieces
"=> 3"
```

`{ #category : #accessing }` is the method's protocol. What the [header](classes.md#the-class-header) can say has a page of its own. This format
is *Tonel*, which other Smalltalks use as well. In the browser, **Export as Tonel** shows a class in it.

## Methods for a class of another package

A package can add methods to a class that isn't its own, in a file named after that class. `src/Shop/Integer.extension.st`:

```smalltalk src/Shop/Integer.extension.st
Extension { #name : #Integer }

{ #category : #'*Shop' }
Integer >> dozens [
	^ self * 12
]
```

```smalltalk
3 dozens
"=> 36"
```

In the browser, give the method the protocol `*Shop`: the package's name behind a star. Then it goes into this file.

**The star says to which package a method belongs,** and nothing else does: the browser, an export and the tools go by it. With a
protocol it reads `*Shop-accessing`. So in the folder of Shop the category has to name Shop, as soon as the class is another package's:

```smalltalk src/Shop/Integer.extension.st
Extension { #name : #Integer }

{ #category : #accessing }
Integer >> dozens [
	^ self * 12
]
"=> src/Shop/Integer.extension.st:4:1: Integer >> dozens: Shop adds this method to a class of Kernel-Numbers, so its category has to name Shop, and `accessing` names none. Write { #category : #'*Shop-accessing' } …"
```

Capitals count. If there is a package Shop-Core too, `*Shop-Core-accessing` names that one, wherever it stands: the longest name of a
package counts. So the browser refuses a new package Shop-Core as long as Shop has a method in such a category, and says what to save first.
A program may define it all the same. With the first thing that you save into Shop-Core these methods move from Shop's folder to its own.
The build names all such methods at once. Where a whole folder has plain protocols, this line puts the star before them, on macOS
and Linux:

```sh
perl -pi -e "s/^\{ #category : #?'?([^*'\s][^']*?)'? \}/{ #category : #'*Shop-\$1' }/" src/Shop/*.extension.st
```

It changes the files, so commit them before, and look at the difference after. A method without a category, or with a star that names another
package, it leaves to you.

In standard Smalltalk such a method may also replace one that is there, for everybody. In ManyTalk **a class of the kernel takes only messages
that it doesn't understand yet,** not even from a superclass. The kernel counts on its own methods, and so do all other packages:

```smalltalk src/Shop/Integer.extension.st
Extension { #name : #Integer }

{ #category : #'*Shop' }
Integer >> isNil [
	^ self = 0
]
"=> src/Shop/Integer.extension.st:4: Integer >> isNil would override Object >> isNil, a method of the kernel's package Kernel-Objects …"
```

A class of yours below one of the kernel's may have any method of its superclasses anew, as usual. And no two files give the same class the
same method.

## Settings for classic code

Code from another Smalltalk assigns its [temporaries](../language.md#temporaries) and its [class variables](class-side.md) wherever it likes.
Two settings in `package.st` let a whole package do so until it is converted:

```smalltalk src/Old-Shop/package.st
"Brought along, not converted yet."
Package {
	#name : #'Old-Shop',
	#requires : [ #'Kernel-Objects' ],
	#temporaries : #classic,
	#classVariables : #classic
}
```

```smalltalk
Class {
	#name : #OldTill,
	#superclass : #IdentityObject,
	#classVars : [ 'Total' ],
	#category : 'Old-Shop'
}
```

```smalltalk method OldTill class
add: aNumber
	| sum |
	sum := Total ifNil: [ 0 ].
	sum := sum + aNumber.
	^ Total := sum
```

```smalltalk
OldTill add: 3.
OldTill add: 4
"=> 7"
```

- `#temporaries : #classic` makes every temporary a `var`.
- `#classVariables : #classic` makes every class variable a `var`: one for all processes, and for what can be shared alone.
- The settings hold for the methods of this package. What you evaluate in the workspace follows the usual rules.

`manytalk convert <dir> --in-place` writes the declarations that the code needs, and then the package can do without the settings. What else
classic code finds different: the [compatibility plan](../compatibility-plan.md).

## Is it all right?

`manytalk build --project shop` compiles everything and says what is wrong, with file, line and column. [`manytalk lint`](../cli.md#lint) looks
for more: blocks that take along what can't cross, plans that name too much or too little, classes and packages without a comment.

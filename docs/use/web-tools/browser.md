# The browser

*Reference of the tab Browser, one of the [web tools](../web-tools.md). Learn it first:
[2. Your first class](../../learn/02-your-first-class.md).*

Here you read and change the code of the living image. Four lists stand side by side: packages, classes, protocols and
selectors, which are the names of the methods. Below them stands what you have chosen last, ready to be edited.

![The browser: four lists, each with its menu button, above the source of a method with Save, Revert and the protocol's field](../images/web-tools/browser.png)

- [Read code](#read-code) · [Find a class](#find-a-class) · [Who implements it, who sends it?](#who-implements-it-who-sends-it)
- [Write a method](#write-a-method) · [Protocols](#protocols)
- [Define a class](#define-a-class) · [Change a class](#change-a-class) · [Retired classes](#retired-classes) ·
  [Packages](#packages)
- [When somebody else changes the same code](#when-somebody-else-changes-the-same-code) ·
  [Files changed outside ManyTalk](#files-changed-outside-manytalk)
- [Menus and keys](#menus-and-keys)

## Read code

1. Choose a package, and its classes appear.
2. Choose a class. Below the lists you see its definition and its comment.
3. Choose **Instance** or **Class** above the protocols: the methods of the objects, or those of the class itself.
4. Choose a protocol, a group of methods, and then a method.

Above a method's source stand its class, its protocol, and whether the machine does it directly (*primitive …*).

**Hierarchy**, above the classes, shows each class under its superclass. A superclass from another package is grey and can't
be chosen there. **Flat** goes back to the plain list.

Classes that a program made while it ran, and that belong to no package, stand under *(unpackaged)*.

## Find a class

**Package ▾ › Find class…** opens a small window. Type a part of the name, in upper or lower case:

| You type | You find, for example |
|---|---|
| the beginning: `ordered` | OrderedCollection |
| its capitals: `OC` or `OrdCol` | OrderedCollection |
| any part: `collection` | every class with this in its name |

The best matches come first, fifty at most. Up and Down choose, Return opens the class in its package, Escape closes the window.

## Who implements it, who sends it?

Choose a method, and then in **Method ▾**:

- **Implementors**: every class that has a method of this name.
- **Senders**: every method that sends this message, or names it.

**Class ▾ › Class references** lists the methods that name the class.

The list opens above the source and stays there, up to date, until you press **Close**. Choose a line, and the lists below go
to that method. **More** shows the next hundred.

Some messages, such as `+` or `ifTrue:`, are built into the language, and the senders can't be found completely. A sentence
above the list says so. Methods marked *retired* in the class references still work with a removed class of that name. Save
such a method once more, and it uses the new one.

## Write a method

1. Choose the class, **Instance** or **Class**, and a protocol if you want one.
2. Choose **Method ▾ › New method…**. Write the name with its arguments, and below it what the method does.
3. Write the protocol into the field at the bottom right, or leave it.
4. Press **Save**, or Ctrl-S (Cmd-S on macOS).

The line at the bottom says *Saved Account >> deposit:*, and behind it which file was written. If no file stands there, the
method lives in the image alone.

**If the method doesn't compile**, nothing changes. A mark under the source shows the place and what is wrong.

To change a method, choose it, edit it and save. **Revert** brings back the source as the image has it. **Method ▾ › Remove
method…** removes it and asks first.

You can also try something out in the source: select an expression and press Ctrl-D, Ctrl-P or Ctrl-I, as in the
[Workspace](../web-tools.md#the-workspace-and-the-transcript).

A method with the heading *derived* was made from the class's definition. To change it, change the definition.

### A method for a class of ManyTalk's

With `--project`, the methods that came with ManyTalk can't be changed or removed. You can add methods of your own to its
classes, though. They then belong to a package of yours:

1. Choose the class, for example Integer, and **Method ▾ › New method…**.
2. Write a star and the name of your package into the protocol field: `*Bank`. Capitals count: a name that no package has is refused.
3. Save. The method goes into the file `Integer.extension.st` of your package.

A message that the class understands already, from a superclass too, is refused.

## Protocols

A protocol is a group of methods, and nothing else. It is there as soon as a method names it.

- **Protocol ▾ › New protocol…** makes an empty one. Until you save a method into it, only your tab knows it. It stands in
  italics.
- **Protocol ▾ › Remove protocol…** removes an empty one at once. One that has methods is removed **with its methods**, after
  a question that says how many.

To move a method to another protocol, write the other name into its field and save.

## Define a class

1. Choose the package, and **Class ▾ › New class…**.
2. The upper text is the definition. Change the name, and the superclass if you need to, and list the instance variables.
3. The lower text is the comment. Say what the class is for. It may stay empty.
4. Press **Save**.

```
Class {
	#name : #Account,
	#superclass : #IdentityObject,
	#instVars : [ 'balance' ],
	#category : 'Bank'
}
```

For objects that never change, [values](../glossary.md#identity-object), write `#superclass : #ValueObject`, `#kind : #value`
and `#fields` in place of `#instVars`. How a class holds variables of its own stands in [the
language](../language.md#class-side-state). If the definition can't be read, a mark shows the place.

Drag the bar between definition and comment to give one of them more room. With the keyboard: Shift-Tab from the comment reaches
the bar; Up and Down move it, Home and End go to the limits, and Return folds the definition and unfolds it.

## Change a class

Choose the class, change its definition or its comment, and press **Save**. ManyTalk first says what the change means:

| The page says | It means |
|---|---|
| *No change* | the definition is as it was |
| *An ordinary change …: applied in place* | done. The comment, the category, the package and a further class variable are such changes |
| *Saved Account: 12,408 objects have the new variable currency* | done. You have written a further instance variable: the class has it, and so has every object that was there, with `nil` in it. A warning names the methods that used something else of that name |
| *Saved Account: 412 objects no longer have limit* | done. You have left a variable out, and it is gone with its values. Where an object had one, the page [has asked before](#remove-or-rename-a-variable) |
| *Saved Account: ceiling is called limit now in 412 objects, and its values stay* | done. The methods that use the variable have the new name, and the line names them |
| *Saved Account: the order of the variables has changed, every value stays* | done |
| *The existing class can't take this change: …* | the sentence goes on with the reason and what to do instead |
| *The existing class can't take this change (…)* | the objects that exist already have another shape. So it is with the superclass, the fields of a value class, and a class variable that goes |
| *… and there is no new version* | the class has subclasses, which would stay behind under the old one. The sentence names them |
| *Refused …* | for example a new name: define a class with the new name and remove the old one |

Where the objects that exist can't have the change, the button **Create new version** appears. It makes a new class of the same
name, with your definition and all its methods. Objects made before keep the old class, which is now
[retired](#retired-classes). Whatever the image makes from now on is of the new one.

### Remove or rename a variable

When objects would lose something, or ManyTalk can't know what you mean, **Save** asks under the definition. Nothing is saved until you
answer. **Cancel** and the Escape key change nothing. Your text stays, also what you have written into the methods: it is there again when you
press Save the next time, until the class is saved or you close the page.

- **You have left a variable out.** *412 objects have a value in `limit`. Remove it, and the values are gone.* **Remove** saves the class. If no
  object has a value in it, the page doesn't ask.
- **Methods use a variable that you have left out.** The page shows each of them, also those of classes below. Correct them there: they are
  saved together with the class. As long as one doesn't compile, nothing is saved, and the page says which.
- **Something has changed while you were writing.** Nothing is saved then. If more objects have a value by now, the page asks again with the new
  number. If somebody else has saved one of the methods, theirs stands beneath yours: correct yours to fit, or press **Take theirs**.
- **You have written a new name in the place of an old one.** *Is `limit` the new name of `ceiling`?* **Yes, its values stay** also puts the
  new name into every method that uses the variable. **No, remove ceiling and add limit** makes it another variable; if objects have a value
  in the old one, the first question follows. With several variables at once you choose for each one what becomes of it, and can save when
  none is left open.

If classes below have objects, the line after it counts them for each class: *412 objects no longer have limit (400 of Account, 12 of
Savings)*. Values that are gone don't come back with the variable: write it into the definition again, and it holds `nil`.

What this does to running code, and how a program makes the same change, is in [Changing a
class](../language/classes.md#one-more-instance-variable).

To move a class to another package, write `#package : #OtherPackage` into its definition. The old file stays and has to be deleted
by hand. A warning names it.

**Class ▾ › Remove class…** removes the class after a question. One with subclasses, and one of ManyTalk's own, is refused.
The file stays here too, and a warning names it.

**Export as Tonel**, in **Class ▾** and **Package ▾**, shows the text of the files that a project would have, with **Copy**.

## Retired classes

A class is *retired* when its name leads to another class now, or to none: after **Create new version** and after **Remove
class…**. It stands in the list in italics, with its number, as in *v1 retired*. Its objects still work. You can read it and
not change it.

## Packages

| **Package ▾** | |
|---|---|
| **New package…** | asks for a name, for the packages that it needs, with spaces or commas between them, and for a comment. **Define** makes it. If [methods of another package](../language/packages.md#methods-for-a-class-of-another-package) would be its own by their category, it is refused, and says what to save first |
| **Edit package…** | changes what it needs and its comment. The name stays. With `--project` it is off for ManyTalk's own packages |
| **Remove package…** | removes an empty package. Remove its classes first, and its methods in classes of other packages. The folder has to be deleted by hand |

What a package needs are the packages whose classes its own code names. `Kernel-Objects` is filled in already; nearly every
package needs it.

## When somebody else changes the same code

Another tab, a program or [Claude](../claude-code/changes-and-recovery.md) may change what you are looking
at. The browser keeps up by itself, and the line at the bottom says who changed what, and when.

If you have unsaved text, it is never overwritten. Three texts appear side by side instead: what you started from, *theirs* and
*yours*, each with its differences. You choose:

| Button | What happens |
|---|---|
| **Keep mine** | yours is saved over theirs. Theirs stays in view until you press **Close** |
| **Take theirs** | theirs is shown. **Put mine back** returns your text, until you take theirs another time |
| **Merge** | your text stays in the editor, with theirs above it. Put the two together and press **Save** |

The same happens when you save and somebody was faster, or when you make a method or a class that somebody has just made.

Your unsaved text survives a reload of the page.

## Files changed outside ManyTalk

With `--project` or `--sources-dir`, the image notices within seconds when a file changes outside it: in your editor, by
`git checkout`, or by another program. A bar at the bottom names the files and what differs in them. Until you have loaded
them, saving to these classes is refused, so that neither side is lost.

1. Press **Load from disk…**. Each difference is shown, from the image's version (`-`) to the file's (`+`).
2. If something was changed on both sides, tick it to keep the image's version, which is then written into the file.
3. Press **Load**.
4. If a file leaves out a variable in which objects have a value, or has a new name in the place of an old one, the page asks what **Save**
   [would ask](#remove-or-rename-a-variable), one file after the other, and loads nothing before you have answered. **Cancel** leaves this file out:
   it stays listed, and the others are loaded. If a new name also has to come into a method of another file that has changed, the page says which
   file you have to load together with it.

If a change can't be taken in while the image runs, the page says why. Start the server again then: it reads all files anew.
So it is with a package that is new or gone, and with a change of a class that would need a new version.

Of a file that no build would take nothing is loaded. The page names the line and the reason. Mend it in the file, and load
again: until then whatever else has changed in this file waits too.

If you undo the change in the file, the bar goes away by itself.

## Menus and keys

Each list has its menu: press its button (**Package ▾**, **Class ▾**, **Protocol ▾**, **Method ▾**), or press the right mouse
button on a line. An entry in grey doesn't fit what you have chosen.

| Key | In a list | In a menu |
|---|---|---|
| Up, Down, Home, End | choose a line | go to an entry |
| a letter | | go to the next entry that begins with it |
| Return | | do it |
| Shift-F10, or the menu key | open the menu | |
| Escape | | close it |

| Key (Cmd on macOS) | In an editor |
|---|---|
| Ctrl-S | save |
| Ctrl-D, Ctrl-P, Ctrl-I | evaluate what is selected in a method: do it, print it, inspect it |
| Tab | writes a tab. Shift-Tab leaves the editor |

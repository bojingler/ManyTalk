"Each way in which the file of a method can change, and what has to hold after it: every method is in one file, its own, or a sentence has said that it is not. No build takes a method from two files, and what is in none is gone with the image.

The class side has the table, by what changes. A row is { the way. packages there are beside WayBase and WayShop. methods there are, { method. category. file }. steps. where each method is then, in no file without one. words that were said, or nil }; a file is its package and its kind. WayBase has the class WayItem, and WayShop has WayOrder. The steps are my methods under the protocol steps, sent in turn: save:in: and the others are what the browser and Claude do, those with evaluated in their names what an evaluation or a program does, which writes no file, and those with byHand what somebody does to the files. testRandomSteps takes the same steps at random."
Class {
	#name : #SourcesWriterWaysTest,
	#superclass : #TestCase,
	#instVars : [ 'files', 'writer', 'said', 'byTools' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
SourcesWriterWaysTest class >> randomMethods [
	^ #('WayItem>>a' 'WayItem>>b' 'WayItem class>>a' 'WayOrder>>a' 'WayOrder>>b' 'WayOrder class>>b')
]

{ #category : #constants }
SourcesWriterWaysTest class >> folders [
	^ #('WayShop' 'WayShop-Core' 'WayShop-Core-Web' 'WayMore')
]

{ #category : #constants }
SourcesWriterWaysTest class >> refusableFiles [
	^ #('WayShop.extension' 'WayMore.extension' 'WayShop.class')
]

{ #category : #ways }
SourcesWriterWaysTest class >> waysOfCategories [
	"The category of a method changes: by a save, or by an evaluation, which writes no file."
	^ #(
		('a category changed, out of a class' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((save:in: 'WayOrder>>a' '*WayMore-x') (save:in: 'WayOrder>>b' '*WayMore-x'))
			(('WayOrder>>a' 'WayMore.extension') ('WayOrder>>b' 'WayMore.extension')) nil)
		('a category changed, into a class' ('WayMore')
			(('WayOrder>>a' '*WayMore-x' 'WayMore.extension') ('WayOrder>>b' '*WayMore-x' 'WayMore.extension'))
			((save:in: 'WayOrder>>a' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayMore.extension')) nil)
		('a category changed, from star to star' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension') ('WayItem>>b' '*WayShop-x' 'WayShop.extension'))
			((save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b' 'WayShop.extension')) nil)
		('an evaluation changed it, and another is saved there' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((evaluated:in: 'WayItem>>a' '*WayMore-x') (save:in: 'WayItem>>b' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b' 'WayMore.extension')) 'WayItem >> a went with this save')
		('the same out of a class' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((evaluated:in: 'WayOrder>>a' '*WayMore-x') (save:in: 'WayOrder>>b' '*WayMore-x'))
			(('WayOrder>>a' 'WayMore.extension') ('WayOrder>>b' 'WayMore.extension')) 'WayOrder >> a went with this save')
		('the same on the class side' ('WayMore')
			(('WayOrder class>>a' 'x' 'WayShop.class'))
			((evaluated:in: 'WayOrder class>>a' '*WayMore-x') (save:in: 'WayOrder class>>b' '*WayMore-x'))
			(('WayOrder class>>a' 'WayMore.extension') ('WayOrder class>>b' 'WayMore.extension')) 'WayOrder class >> a went with this save')
		('an evaluation changed it to the class''s own, and another is saved there' ('WayMore')
			(('WayOrder>>a' '*WayMore-x' 'WayMore.extension'))
			((evaluated:in: 'WayOrder>>a' 'x') (save:in: 'WayOrder>>b' 'x') (save:in: 'WayOrder>>a' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.class')) 'WayOrder >> a went with this save')
		('an evaluation changed it, and the class is saved' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class') ('WayOrder>>b' '*WayMore-x' 'WayMore.extension'))
			((evaluated:in: 'WayOrder>>a' '*WayMore-x') (evaluated:in: 'WayOrder>>b' 'x') (saveClass: 'WayOrder'))
			(('WayOrder>>a' 'WayMore.extension') ('WayOrder>>b' 'WayShop.class')) nil)
		('an evaluation removed it, and it is saved elsewhere' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((evaluatedRemove: 'WayItem>>a') (save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension')) 'WayItem >> a went with this save')
		('removed after an evaluation changed its category' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((evaluated:in: 'WayItem>>a' '*WayMore-x') (remove: 'WayItem>>a'))
			(('WayItem>>a')) nil))
]

{ #category : #ways }
SourcesWriterWaysTest class >> waysOfNewPackages [
	"A package is defined, and a star names it from then on."
	^ #(
		('a package with a longer name is defined later' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedDefine: 'WayShop-Core') (save:in: 'WayItem>>b' '*WayShop-Core-x'))
			(('WayItem>>a' 'WayShop-Core.extension') ('WayItem>>b' 'WayShop-Core.extension')) 'WayItem >> a went with this save')
		('the same, the class''s only star method there, removed' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedDefine: 'WayShop-Core') (remove: 'WayItem>>a'))
			(('WayItem>>a')) nil)
		('the same, saved into a third' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedDefine: 'WayShop-Core') (evaluatedDefine: 'WayShop-Core-Web') (save:in: 'WayItem>>a' '*WayShop-Core-Web-x'))
			(('WayItem>>a' 'WayShop-Core-Web.extension')) 'WayItem >> a went with this save')
		('a neighbour there can''t leave its old file' ()
			(('WayOrder>>b' '*WayShop-Core-x' 'WayShop.extension') ('WayOrder>>a' 'x' 'WayShop.class'))
			((evaluatedDefine: 'WayShop-Core') (refuse:of: 'WayShop.class' 'WayOrder') (save:in: 'WayOrder>>a' '*WayShop-Core-x') (save:in: 'WayItem>>a' '*WayShop-Core-x'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.extension') ('WayItem>>a')) 'Methods of WayShop-Core are still in WayShop/WayOrder.extension.st and can not leave it now')
		('the same, and the file can be written again' ()
			(('WayOrder>>b' '*WayShop-Core-x' 'WayShop.extension') ('WayOrder>>a' 'x' 'WayShop.class'))
			((evaluatedDefine: 'WayShop-Core') (refuse:of: 'WayShop.class' 'WayOrder') (save:in: 'WayOrder>>a' '*WayShop-Core-x') (save:in: 'WayItem>>a' '*WayShop-Core-x') (accept:of: 'WayShop.class' 'WayOrder') (saveClass: 'WayItem'))
			(('WayOrder>>a' 'WayShop-Core.extension') ('WayOrder>>b' 'WayShop-Core.extension') ('WayItem>>a' 'WayShop-Core.extension')) nil)
		('its folder has files that no build has read' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (define: 'WayMore'))
			(('WayItem>>a' 'WayMore.extension')) 'there are files in it that the image has not got: WayMore/WayItem.extension.st. They are new on disk now')
		('the same, defined by an evaluation, and a method saved there' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (evaluatedDefine: 'WayMore') (save:in: 'WayOrder>>b' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayOrder>>b' 'WayMore.extension')) 'there are files in it that the image has not got')
		('the same, and the method is in the file that lies there, word for word' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (evaluatedDefine: 'WayMore') (save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension')) 'there are files in it that the image has not got')
		('a method goes to a package whose folder has it word for word, and is removed there' ()
			(('WayOrder>>b' '*WayShop-x' 'WayShop.extension'))
			((lies:in:into: 'WayOrder>>b' '*WayMore-x' 'WayMore.extension') (evaluatedDefine: 'WayMore') (save:in: 'WayOrder>>b' '*WayMore-x') (remove: 'WayOrder>>b'))
			(('WayOrder>>b' 'WayMore.extension')) 'WayMore/package.st was not written')
		('the same, and the file that it goes into lies there' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (evaluatedDefine: 'WayMore') (save:in: 'WayItem>>b' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b')) 'WayMore/WayItem.extension.st was not written')
		('its folder has a method that another file has' ()
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (define: 'WayMore'))
			(('WayItem>>a' 'WayShop.extension')) 'WayMore/package.st was not written. WayItem >> a is in two files now, WayMore/WayItem.extension.st and WayShop/WayItem.extension.st, and no build takes that. Delete it in WayMore/WayItem.extension.st')
		('the same, and it is deleted there' ()
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (define: 'WayMore') (byHandDelete:of: 'WayMore.extension' 'WayItem') (save:in: 'WayItem>>b' '*WayMore-x'))
			(('WayItem>>a' 'WayShop.extension') ('WayItem>>b' 'WayMore.extension')) 'WayMore/package.st was not written')
		('its folder has the file that another package''s method would go into' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((lies:in:into: 'WayItem>>b' '*WayShop-Core-x' 'WayShop-Core.extension') (define: 'WayShop-Core'))
			(('WayItem>>a' 'WayShop.extension')) 'WayShop-Core/package.st was not written. WayItem >> a in WayShop/WayItem.extension.st would go into WayShop-Core/WayItem.extension.st, which the image has not got: move that file away')
		('the files that nobody took in, and one of their methods is saved elsewhere' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayMore-x' 'WayMore.extension') (define: 'WayMore') (save:in: 'WayItem>>a' '*WayShop-x'))
			(('WayItem>>a' 'WayMore.extension')) 'WayMore/WayItem.extension.st was not written')
		('its folder has a class that another package has' ()
			()
			((lies:in:into: 'WayOrder>>a' 'x' 'WayMore.class') (define: 'WayMore'))
			(('WayOrder>>a')) 'WayMore/WayOrder.class.st has the class WayOrder. WayShop/WayOrder.class.st has it too, and no build takes it from two files: delete one of them')
		('its folder has a method for another package' ()
			()
			((lies:in:into: 'WayItem>>a' '*WayShop-x' 'WayMore.extension') (define: 'WayMore'))
			(('WayItem>>a')) 'WayMore/WayItem.extension.st has WayItem >> a in a category that does not name WayMore')
		('the image has it in a third, which has no package.st' ()
			(('WayItem>>a' '*WayShop-Core-Web-x' 'WayShop.extension'))
			((evaluatedDefine: 'WayShop-Core-Web') (evaluatedDefine: 'WayShop-Core') (save:in: 'WayItem>>b' '*WayShop-Core-x') (save:in: 'WayItem>>c' '*WayShop-Core-Web-x'))
			(('WayItem>>a' 'WayShop-Core-Web.extension') ('WayItem>>b' 'WayShop-Core.extension') ('WayItem>>c' 'WayShop-Core-Web.extension')) 'In the image it belongs to WayShop-Core-Web, which only an evaluation has defined'))
]

{ #category : #ways }
SourcesWriterWaysTest class >> waysOfOtherFiles [
	"A method is in a file that its category does not name, or its package was removed and the folder left."
	^ #(
		('a package with a longer name, for which the file has what an evaluation removed' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedRemove: 'WayItem>>a') (define: 'WayShop-Core'))
			(('WayItem>>a' 'WayShop.extension')) 'WayShop-Core/package.st was not written. WayShop/WayItem.extension.st has WayItem >> a under the star of WayShop-Core')
		('the same, and it is saved again' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedRemove: 'WayItem>>a') (define: 'WayShop-Core') (save:in: 'WayItem>>a' '*WayShop-Core-x'))
			(('WayItem>>a' 'WayShop-Core.extension')) 'WayItem >> a went with this save')
		('a method removed while its file waits for another one' ('WayMore')
			(('WayOrder>>a' '*WayMore-x' 'WayMore.extension') ('WayOrder>>b' '*WayMore-x' 'WayMore.extension'))
			((protect: 'WayMore') (save:in: 'WayOrder>>b' 'x') (remove: 'WayOrder>>a') (open: 'WayMore') (saveClass: 'WayItem'))
			(('WayOrder>>a') ('WayOrder>>b' 'WayShop.class')) 'WayOrder >> b stays in WayMore/WayOrder.extension.st as it was')
		('the same with the class''s last method there' ('WayMore')
			(('WayOrder>>a' '*WayMore-x' 'WayMore.extension'))
			((protect: 'WayMore') (save:in: 'WayOrder>>a' 'x') (remove: 'WayOrder>>a') (open: 'WayMore') (saveClass: 'WayItem'))
			(('WayOrder>>a')) 'WayOrder >> a stays in WayMore/WayOrder.extension.st as it was')
		('a category changed twice while the file waits' ('WayMore')
			(('WayOrder>>a' '*WayMore-x' 'WayMore.extension'))
			((protect: 'WayMore') (save:in: 'WayOrder>>a' 'x') (save:in: 'WayOrder>>a' '*WayShop-x') (open: 'WayMore') (saveClass: 'WayItem'))
			(('WayOrder>>a' 'WayShop.extension')) 'WayOrder >> a stays in WayMore/WayOrder.extension.st as it was')
		('a package with a longer name, another class saved into it' ()
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop.extension'))
			((evaluatedDefine: 'WayShop-Core') (save:in: 'WayOrder>>b' '*WayShop-Core-x'))
			(('WayItem>>a' 'WayShop-Core.extension') ('WayOrder>>b' 'WayShop-Core.extension')) 'WayItem >> a went with this save')
		('a package with a longer name removed, its folder left' ('WayShop-Core')
			()
			((removePackage: 'WayShop-Core') (save:in: 'WayItem>>a' '*WayShop-Core-x'))
			(('WayItem>>a')) 'WayShop/WayItem.extension.st was not written: `*WayShop-Core-x` names WayShop-Core for the next build')
		('the same, and the file that waits loses a method' ('WayShop-Core' 'WayShop-Core-Web')
			(('WayItem>>a' '*WayShop-Core-x' 'WayShop-Core.extension'))
			((removePackage: 'WayShop-Core-Web') (save:in: 'WayItem>>b' '*WayShop-Core-Web-x') (save:in: 'WayItem>>a' '*WayShop-x'))
			(('WayItem>>a' 'WayShop-Core.extension') ('WayItem>>b')) 'WayShop-Core/WayItem.extension.st was not written: `*WayShop-Core-Web-x` names WayShop-Core-Web for the next build')
		('a file whose categories name another package, a neighbour saved' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayMore.extension'))
			((save:in: 'WayItem>>b' '*WayShop-x'))
			(('WayItem>>a' 'WayShop.extension') ('WayItem>>b' 'WayShop.extension')) 'WayItem >> a went with this save')
		('the same, the method saved' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayMore.extension'))
			((save:in: 'WayItem>>a' '*WayShop-x'))
			(('WayItem>>a' 'WayShop.extension')) 'WayItem >> a went with this save')
		('a plain category in an extension file, saved' ('WayMore')
			(('WayOrder>>a' 'x' 'WayMore.extension'))
			((save:in: 'WayOrder>>a' 'x'))
			(('WayOrder>>a' 'WayShop.class')) 'WayOrder >> a went with this save'))
]

{ #category : #ways }
SourcesWriterWaysTest class >> waysOfClassesAndHands [
	"A class is made again, somebody edits the files, or one can not be written."
	^ #(
		('a class removed and made again, its files left' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class') ('WayOrder>>b' '*WayMore-x' 'WayMore.extension'))
			((removeClass: 'WayOrder') (make:in: 'WayOrder' 'WayShop') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>a') ('WayOrder>>b' 'WayShop.class')) 'WayOrder >> b went with this save')
		('the same, made again in another package' ('WayMore')
			(('WayOrder>>b' '*WayMore-x' 'WayMore.extension'))
			((removeClass: 'WayOrder') (byHandDelete:of: 'WayShop.class' 'WayOrder') (make:in: 'WayOrder' 'WayMore') (save:in: 'WayOrder>>b' 'x'))
			(('WayOrder>>b' 'WayMore.class')) 'WayOrder >> b went with this save')
		('a class that an evaluation made, with a star method' ('WayMore')
			()
			((evaluatedMake:in: 'WayORDER' 'WayMore') (evaluated:in: 'WayORDER>>a' '*WayShop-x') (evaluated:in: 'WayORDER>>b' 'x') (save:in: 'WayORDER>>c' 'x'))
			(('WayORDER>>a' 'WayShop.extension') ('WayORDER>>b' 'WayMore.class') ('WayORDER>>c' 'WayMore.class')) nil)
		('moved by hand from file to file, and taken in' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((byHandMove:from:to:in: 'WayItem>>a' 'WayShop.extension' 'WayMore.extension' '*WayMore-x') (save:in: 'WayItem>>b' '*WayShop-x') (save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b' 'WayShop.extension')) nil)
		('copied by hand into another file, and taken in' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((byHandCopy:to:in: 'WayItem>>a' 'WayMore.extension' '*WayMore-x'))
			(('WayItem>>a' 'WayMore.extension' 'WayShop.extension'))
			'WayItem >> a is in two files now, WayMore/WayItem.extension.st and WayShop/WayItem.extension.st, and no build takes that. Delete it in WayShop/WayItem.extension.st: its category, `*WayMore-x`, puts it in the other')
		('the old file can''t be written' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((refuse:of: 'WayShop.extension' 'WayItem') (save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayShop.extension')) 'WayShop/WayItem.extension.st was not written')
		('the same, and it can be again' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((refuse:of: 'WayShop.extension' 'WayItem') (save:in: 'WayItem>>a' '*WayMore-x') (accept:of: 'WayShop.extension' 'WayItem') (saveClass: 'WayOrder'))
			(('WayItem>>a' 'WayMore.extension')) nil)
		('the same, where the file that waits loses a method too' ('WayMore')
			(('WayOrder>>a' 'x' 'WayShop.class') ('WayOrder>>b' '*WayShop-x' 'WayShop.extension'))
			((evaluated:in: 'WayOrder>>a' '*WayMore-x') (evaluated:in: 'WayOrder>>b' 'x') (refuse:of: 'WayShop.extension' 'WayOrder') (saveClass: 'WayOrder'))
			(('WayOrder>>a' 'WayShop.class') ('WayOrder>>b' 'WayShop.extension')) 'WayShop/WayOrder.extension.st was not written')
		('the old file is in a folder that the tools can''t read' ('WayMore')
			(('WayItem>>a' '*WayMore-x' 'WayMore.extension'))
			((hide: 'WayMore') (save:in: 'WayItem>>a' '*WayShop-x'))
			(('WayItem>>a' 'WayMore.extension')) 'WayMore/WayItem.extension.st was not written, the image alone has the change: its folder is a link')
		('the same, and it is removed' ('WayMore')
			(('WayItem>>a' '*WayMore-x' 'WayMore.extension'))
			((hide: 'WayMore') (remove: 'WayItem>>a'))
			(('WayItem>>a' 'WayMore.extension')) 'WayMore/WayItem.extension.st was not written, the image alone has the change: its folder is a link')
		('the same, and somebody takes it out there' ('WayMore')
			(('WayItem>>a' '*WayMore-x' 'WayMore.extension'))
			((hide: 'WayMore') (save:in: 'WayItem>>a' '*WayShop-x') (byHandDelete:of: 'WayMore.extension' 'WayItem') (saveClass: 'WayOrder'))
			(('WayItem>>a' 'WayShop.extension')) 'its folder is a link')
		('the new file can''t be written' ('WayMore')
			(('WayItem>>a' '*WayShop-x' 'WayShop.extension'))
			((refuse:of: 'WayMore.extension' 'WayItem') (save:in: 'WayItem>>a' '*WayMore-x'))
			(('WayItem>>a' 'WayShop.extension')) 'WayMore/WayItem.extension.st was not written'))
]

{ #category : #ways }
SourcesWriterWaysTest class >> waysOfCapitals [
	"Two names differ in capitals alone."
	^ #(
		('a class whose name differs in capitals, on a disk that ignores them' ()
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((ignoreCapitals) (make:in: 'WayORDER' 'WayShop') (save:in: 'WayORDER>>b' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayORDER>>b')) 'WayShop/WayORDER.class.st was not written, the image alone has the change: it is the file of WayOrder here')
		('the same on a disk that tells them apart' ()
			(('WayOrder>>a' 'x' 'WayShop.class'))
			((make:in: 'WayORDER' 'WayShop') (save:in: 'WayORDER>>b' 'x'))
			(('WayOrder>>a' 'WayShop.class') ('WayORDER>>b' 'WayShop.class')) 'WayShop/WayORDER.class.st and WayShop/WayOrder.class.st differ in capitals alone')
		('a package whose name differs in capitals, on a disk that ignores them' ('WayMore')
			(('WayItem>>a' '*WayMore-x' 'WayMore.extension'))
			((ignoreCapitals) (define: 'WayMORE') (save:in: 'WayItem>>b' '*WayMORE-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b')) 'WayMORE/package.st was not written, the image alone has the change: its folder is that of WayMore here')
		('the same on a disk that tells them apart' ('WayMore')
			(('WayItem>>a' '*WayMore-x' 'WayMore.extension'))
			((define: 'WayMORE') (save:in: 'WayItem>>b' '*WayMORE-x'))
			(('WayItem>>a' 'WayMore.extension') ('WayItem>>b' 'WayMORE.extension')) 'WayMORE and WayMore differ in capitals alone'))
]

{ #category : #running }
SourcesWriterWaysTest >> setUp [
	said := OrderedCollection new.
	byTools := Dictionary new.
	files := RecordingFiles new.
	writer := SourcesWriter on: '/sources' files: files
]

{ #category : #running }
SourcesWriterWaysTest >> tearDown [
	| names |
	files := nil.
	names := PackageManager packageNames select: [ :each | each asString asLowercase beginsWith: 'way' ].
	#(WayItem WayOrder WayORDER) do: [ :each | (Smalltalk includesKey: each) ifTrue: [ PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ] ].
	2 timesRepeat: [ (names asArray sorted: [ :a :b | a asString > b asString ]) do: [ :each | PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ] ].
	SystemChangeNotifier flush
]

{ #category : #running }
SourcesWriterWaysTest >> begin: morePackages with: someMethods [
	"The world of a way: its packages, classes and methods in the image, each in its file, which the host has read."
	#('WayBase' 'WayShop') , morePackages do: [ :each | self evaluatedDefine: each. writer syncPackage: each ].
	self evaluatedMake: 'WayItem' in: 'WayBase'.
	self evaluatedMake: 'WayOrder' in: 'WayShop'.
	#('WayItem' 'WayOrder') do: [ :each | writer syncClass: each categories: #() ].
	someMethods do: [ :each |
		self evaluated: (each at: 1) in: (each at: 2).
		self put: (each at: 1) in: (each at: 2) into: (each at: 3) ].
	files takeBases.
	said := OrderedCollection new
]

{ #category : #tests }
SourcesWriterWaysTest >> testWaysOfCategories [
	self tryEach: self class waysOfCategories
]

{ #category : #tests }
SourcesWriterWaysTest >> testWaysOfNewPackages [
	self tryEach: self class waysOfNewPackages
]

{ #category : #tests }
SourcesWriterWaysTest >> testWaysOfOtherFiles [
	self tryEach: self class waysOfOtherFiles
]

{ #category : #tests }
SourcesWriterWaysTest >> testWaysOfClassesAndHands [
	self tryEach: self class waysOfClassesAndHands
]

{ #category : #tests }
SourcesWriterWaysTest >> testWaysOfCapitals [
	self tryEach: self class waysOfCapitals
]

{ #category : #support }
SourcesWriterWaysTest >> tryEach: someWays [
	someWays do: [ :row |
		[ self setUp.
		self begin: (row at: 2) with: (row at: 3).
		(row at: 4) do: [ :step | self perform: step first withArguments: (step copyFrom: 2 to: step size) ].
		(row at: 5) do: [ :each |
			self assert: { row at: 1. each first. (each copyFrom: 2 to: each size) asArray } equals: { row at: 1. each first. self filesWith: each first } ].
		self assert: { row at: 1. ((row at: 5) select: [ :each | each size > 1 ]) size } equals: { row at: 1. self keysInFiles size }.
		(row at: 6) isNil
			ifTrue: [ self assert: { row at: 1. #() asArray } equals: { row at: 1. self saidAboutMoves } ]
			ifFalse: [ self assert: (said anySatisfy: [ :each | each includesSubstring: (row at: 6) ]) description: (row at: 1), ': ', said asArray printString ] ]
				ensure: [ self tearDown ] ].
	self setUp
]

{ #category : #tests }
SourcesWriterWaysTest >> testRandomSteps [
	"The same steps in any order, while files can't be written by turns: no method is ever in two files. In the end each is saved once more, and is in its file."
	1 to: 2 do: [ :seed | | steps |
		steps := self stepsAtRandom: 15 seed: seed.
		[ self setUp. self assert: { seed. steps. nil } equals: { seed. steps. self wrongAfter: steps } ] ensure: [ self tearDown ] ].
	self setUp
]

{ #category : #support }
SourcesWriterWaysTest >> stepsAtRandom: count seed: seed [
	| random pick methods categories refusable packages |
	random := Random seed: seed.
	pick := [ :things | things at: (random nextInt: things size) ].
	methods := self class randomMethods.
	categories := [ :method | pick value: ((method beginsWith: 'WayOrder') ifTrue: [ #('x' 'x' '*WayShop-x') ] ifFalse: [ #('*WayShop-x') ]), #('*WayShop-Core-x' '*WayShop-Core-Web-x' '*WayMore-x') ].
	refusable := self class refusableFiles.
	packages := #('WayShop-Core' 'WayShop-Core-Web' 'WayMore').
	^ ((1 to: count) collect: [ :index | | method |
		method := pick value: methods.
		pick value: {
			{ #save:in:. method. categories value: method }. { #save:in:. method. categories value: method }. { #save:in:. method. categories value: method }.
			{ #evaluated:in:. method. categories value: method }. { #evaluated:in:. method. categories value: method }.
			{ #remove:. method }. { #evaluatedRemove:. method }.
			{ #define:. pick value: packages }. { #evaluatedDefine:. pick value: packages }. { #removePackage:. pick value: packages }.
			{ #saveClass:. 'WayOrder' }.
			{ #protect:. pick value: packages, #('WayShop') }.
			{ #open:. pick value: packages, #('WayShop') }.
			{ #lies:in:into:. method. '*WayMore-x'. 'WayMore.extension' }.
			{ #lies:in:into:. method. '*WayShop-Core-x'. 'WayShop-Core.extension' }.
			{ #refuse:of:. pick value: refusable. pick value: #('WayItem' 'WayOrder') }.
			{ #accept:of:. pick value: refusable. pick value: #('WayItem' 'WayOrder') } } ]) asArray
]

{ #category : #support }
SourcesWriterWaysTest >> wrongAfter: someSteps [
	"Take someSteps in an empty world. Answers { how many steps it took. the methods that no build takes then }, or what is wrong in the end, or nil."
	self begin: #() with: #().
	someSteps doWithIndex: [ :step :index | | twice |
		self perform: step first withArguments: (step copyFrom: 2 to: step size).
		twice := self methodsThatNoBuildTakes.
		twice isEmpty ifFalse: [ ^ { index. twice } ] ].
	self class refusableFiles do: [ :file | #('WayItem' 'WayOrder') do: [ :class | self accept: file of: class ] ].
	self class folders do: [ :each | self open: each ].
	self removeWhatLay.
	writer writeOwed.
	self forgotten isEmpty ifFalse: [ ^ { #forgotten. self forgotten } ].
	"Also what an evaluation has removed and a file still has: a new package waits for it."
	self class randomMethods do: [ :each | ((self methodOf: each) notNil or: [ (self filesWith: each) notEmpty ]) ifTrue: [ self save: each in: '*WayShop-x' ] ].
	writer writeOwed.
	self methodsThatNoBuildTakes isEmpty ifFalse: [ ^ { #end. self methodsThatNoBuildTakes } ].
	writer owedTargets isEmpty ifFalse: [ ^ { #owed. writer owedTargets asArray } ].
	self class randomMethods do: [ :each | ((self methodOf: each) isNil or: [ (self filesWith: each) = #('WayShop.extension') asArray ]) ifFalse: [ ^ { each. self filesWith: each } ] ].
	^ nil
]

{ #category : #tests }
SourcesWriterWaysTest >> testTheWriterLooksOnlyWhereItHasTo [
	"An object has extensions in 200 packages: a save of a method that is in its file reads that one file, and only one that gets a method reads the others, each once."
	| var before |
	self begin: #() with: #(('WayItem>>a' '*WayShop-x' 'WayShop.extension')).
	1 to: 200 do: [ :index | | folder |
		folder := '/sources/Other', index printString, '/'.
		files at: folder, 'package.st' put: 'Package { #name : #Other', index printString, ' }'.
		files at: folder, 'WayItem.extension.st' put: 'Extension { #name : #WayItem }
' ].
	files takeBases.
	before := files reads size.
	self save: 'WayItem>>a' in: '*WayShop-x'.
	self assert: 0 equals: ((files reads copyFrom: before + 1 to: files reads size) select: [ :each | each includesSubstring: '/Other' ]) size.
	before := files reads size.
	self save: 'WayItem>>b' in: '*WayShop-x'.
	self assert: 200 equals: ((files reads copyFrom: before + 1 to: files reads size) select: [ :each | (each includesSubstring: '/Other') and: [ each endsWith: '.extension.st' ] ]) size
]

{ #category : #steps }
SourcesWriterWaysTest >> save: aMethod in: aCategory [
	| method before |
	method := self methodOf: aMethod.
	before := method isNil ifTrue: [ #() ] ifFalse: [ { method category } ].
	(self evaluated: aMethod in: aCategory) ifFalse: [ ^ self ].
	byTools at: aMethod put: #saved.
	self note: (writer syncMethod: (self selectorOf: aMethod) side: (self sideOf: aMethod) className: (self classNameOf: aMethod) categories: before)
]

{ #category : #steps }
SourcesWriterWaysTest >> evaluated: aMethod in: aCategory [
	"An evaluation, or a program, changes the image and no file."
	byTools removeKey: aMethod ifAbsent: [ nil ].
	^ self change: (MethodSave className: (self classNameOf: aMethod) asSymbol side: (self sideOf: aMethod) source: (self sourceOf: aMethod) category: aCategory asSymbol epoch: nil)
]

{ #category : #steps }
SourcesWriterWaysTest >> remove: aMethod [
	| before |
	before := self methodOf: aMethod.
	before isNil ifTrue: [ ^ self ].
	self evaluatedRemove: aMethod.
	byTools at: aMethod put: #removed.
	self note: (writer syncMethod: (self selectorOf: aMethod) side: (self sideOf: aMethod) className: (self classNameOf: aMethod) categories: { before category })
]

{ #category : #steps }
SourcesWriterWaysTest >> evaluatedRemove: aMethod [
	byTools removeKey: aMethod ifAbsent: [ nil ].
	(self methodOf: aMethod) isNil ifFalse: [
		PackageManager apply: (MethodRemoval className: (self classNameOf: aMethod) asSymbol side: (self sideOf: aMethod) selector: (self selectorOf: aMethod)) ifRefused: [ :refusal | self fail: refusal text ] ]
]

{ #category : #steps }
SourcesWriterWaysTest >> define: aPackageName [
	"By the browser or Claude: without their refusal of a name that takes methods, for a file may have such a method all the same."
	self evaluatedDefine: aPackageName.
	self note: (writer syncPackage: aPackageName)
]

{ #category : #steps }
SourcesWriterWaysTest >> evaluatedDefine: aPackageName [
	PackageManager apply: (PackageDefinition name: aPackageName asSymbol requires: (aPackageName = 'WayBase' ifTrue: [ #(#'Kernel-Objects') ] ifFalse: [ #(#WayBase) ]) comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ]
]

{ #category : #steps }
SourcesWriterWaysTest >> removePackage: aPackageName [
	(PackageManager includesPackage: aPackageName asSymbol) ifFalse: [ ^ self ].
	(self change: (PackageRemoval name: aPackageName asSymbol)) ifTrue: [ writer packageRemoved: aPackageName ]
]

{ #category : #steps }
SourcesWriterWaysTest >> saveClass: aName [
	self note: (writer syncClass: aName categories: #())
]

{ #category : #steps }
SourcesWriterWaysTest >> make: aName in: aPackageName [
	self evaluatedMake: aName in: aPackageName.
	self saveClass: aName
]

{ #category : #steps }
SourcesWriterWaysTest >> evaluatedMake: aName in: aPackageName [
	PackageManager apply: (ClassSave package: aPackageName asSymbol definition: 'Class { #name : #', aName, ', #superclass : #IdentityObject, #category : ''', aPackageName, ''' }' comment: 'A probe.') ifRefused: [ :refusal | self fail: refusal text ]
]

{ #category : #steps }
SourcesWriterWaysTest >> removeClass: aName [
	| package |
	package := (Behavior packageOf: (Smalltalk at: aName asSymbol)) asString.
	PackageManager apply: (ClassRemoval className: aName asSymbol) ifRefused: [ :refusal | self fail: refusal text ].
	writer classRemoved: aName package: package
]

{ #category : #steps }
SourcesWriterWaysTest >> byHandDelete: aFile of: aClassName [
	files remove: '/sources/', (self pathOf: aFile of: aClassName)
]

{ #category : #steps }
SourcesWriterWaysTest >> byHandCopy: aMethod to: aFile in: aCategory [
	"Somebody writes the method into another file too, and says yes to taking the file in."
	self put: aMethod in: aCategory into: aFile.
	self evaluated: aMethod in: aCategory.
	self takeIn: (self pathOf: aFile of: (self classNameOf: aMethod))
]

{ #category : #steps }
SourcesWriterWaysTest >> byHandMove: aMethod from: aFile to: anotherFile in: aCategory [
	| old text |
	old := self pathOf: aFile of: (self classNameOf: aMethod).
	text := files textAt: '/sources/', old.
	files at: '/sources/', old put: (text copyFrom: 1 to: (text indexOf: $}) + 1).
	self evaluated: aMethod in: aCategory.
	self put: aMethod in: aCategory into: anotherFile.
	self takeIn: old.
	self takeIn: (self pathOf: anotherFile of: (self classNameOf: aMethod))
]

{ #category : #steps }
SourcesWriterWaysTest >> refuse: aFile of: aClassName [
	files refuse: '/sources/', (self pathOf: aFile of: aClassName)
]

{ #category : #steps }
SourcesWriterWaysTest >> accept: aFile of: aClassName [
	files accept: '/sources/', (self pathOf: aFile of: aClassName)
]

{ #category : #steps }
SourcesWriterWaysTest >> lies: aMethod in: aCategory into: aFile [
	"The method in a file that lies in a folder without a package.st, whoever has put it there. Nothing, where the folder has one or the file is there."
	| folder |
	folder := '/sources/', (aFile copyUpTo: $.), '/'.
	((files textAt: folder, 'package.st') notNil or: [ (files textAt: '/sources/', (self pathOf: aFile of: (self classNameOf: aMethod))) notNil ]) ifTrue: [ ^ self ].
	files passOver: folder.
	self put: aMethod in: aCategory into: aFile
]

{ #category : #steps }
SourcesWriterWaysTest >> protect: aPackageName [
	"The folder is write-protected, with its files."
	self pathsIn: aPackageName do: [ :path | files refuse: path ]
]

{ #category : #steps }
SourcesWriterWaysTest >> open: aPackageName [
	self pathsIn: aPackageName do: [ :path | files accept: path ]
]

{ #category : #support }
SourcesWriterWaysTest >> pathsIn: aPackageName do: aBlock [
	#('package' 'WayItem.class' 'WayItem.extension' 'WayOrder.class' 'WayOrder.extension') do: [ :each | aBlock value: '/sources/', aPackageName, '/', each, '.st' ]
]

{ #category : #support }
SourcesWriterWaysTest >> removeWhatLay [
	"Somebody deletes the files that lay in a folder and that nobody took in. What they had is not the tools' to keep."
	| before |
	before := self class randomMethods collect: [ :each | self filesWith: each ].
	files removeWhatLay.
	self class randomMethods with: before do: [ :each :paths | (self filesWith: each) = paths ifFalse: [ byTools removeKey: each ifAbsent: [ nil ] ] ]
]

{ #category : #support }
SourcesWriterWaysTest >> forgotten [
	"What the tools saved or removed last, and no evaluation changed after, and the files do not have so, though every file can be written again and owedTargets does not name it. Nor what is in the folder of a package that was removed, which is deleted by hand."
	| owed |
	owed := writer owedTargets.
	^ (byTools keys asArray sorted reject: [ :each | | there |
		there := self filesWith: each.
		(there size = ((byTools at: each) == #removed ifTrue: [ 0 ] ifFalse: [ 1 ])
			or: [ there anySatisfy: [ :file | (PackageManager includesPackage: (file copyUpTo: $.) asSymbol) not ] ])
			or: [ (owed includes: (each copyReplaceAll: '>>' with: ' >> ')) or: [ owed includes: 'the class ', (self classNameOf: each) asString ] ] ])
				collect: [ :each | { each. byTools at: each. self filesWith: each } ]
]

{ #category : #steps }
SourcesWriterWaysTest >> hide: aPackageName [
	files hide: '/sources/', aPackageName, '/'
]

{ #category : #steps }
SourcesWriterWaysTest >> ignoreCapitals [
	files ignoreCapitals
]

{ #category : #support }
SourcesWriterWaysTest >> change: aCodeChange [
	"Whether the change was made. A star that names no package is refused, and so is the removal of a package that has methods on another one's classes: the steps at random try both."
	^ (PackageManager apply: aCodeChange ifRefused: [ :refusal | refusal ]) isRefusal not
]

{ #category : #support }
SourcesWriterWaysTest >> methodsThatNoBuildTakes [
	"The methods in two files, and those whose category names another package than their folder's, among the packages that have a package.st."
	| folders found |
	folders := (files paths select: [ :path | path endsWith: '/package.st' ]) collect: [ :path | path copyFrom: '/sources/' size + 1 to: path size - '/package.st' size ].
	found := self methodsInTwoFiles asOrderedCollection.
	files paths do: [ :path | | parts folder var bytes |
		parts := path copyFrom: '/sources/' size + 1 to: path size.
		folder := parts copyFrom: 1 to: (parts indexOf: $/) - 1.
		((path endsWith: '/package.st') not and: [ folders includes: folder ]) ifTrue: [
			bytes := (files textAt: path) utf8Encoded.
			((writer chunksOf: bytes) at: 2) do: [ :chunk | | category |
				category := writer categoryOfChunk: chunk of: bytes.
				((path endsWith: '.class.st')
					ifTrue: [ category isNil or: [ (category beginsWith: '*') not ] ]
					ifFalse: [ category notNil and: [ (Package nameInCategory: category known: [ :name | folders includes: name asString ]) = folder asSymbol ] ])
						ifFalse: [ found add: { path. chunk at: 5. category } ] ] ] ].
	^ found asArray
]

{ #category : #support }
SourcesWriterWaysTest >> takeIn: aPath [
	"The image has the file's methods already; the writer takes the file in, as after adopt_changes."
	| entry answer |
	writer poll.
	entry := writer divergedFiles detect: [ :each | (each at: 1) = aPath ] ifNone: [ nil ].
	answer := writer adopted: aPath hash: (entry isNil ifTrue: [ files hashOf: aPath ] ifFalse: [ entry at: 2 ]) keep: #().
	self assert: #adopted equals: (answer at: 1).
	said addAll: (answer at: 3)
]

{ #category : #support }
SourcesWriterWaysTest >> put: aMethod in: aCategory into: aFile [
	"The method at the end of aFile, as it stands in a repository."
	| path text |
	path := '/sources/', (self pathOf: aFile of: (self classNameOf: aMethod)).
	text := (files textAt: path) ifNil: [ 'Extension { #name : #', (self classNameOf: aMethod), ' }
' ].
	files at: path put: text, '
{ #category : #''', aCategory, ''' }
', (aMethod copyReplaceAll: '>>' with: ' >> '), ' [
	^ 1
]
'
]

{ #category : #support }
SourcesWriterWaysTest >> note: anAnswer [
	said addAll: (anAnswer at: 2)
]

{ #category : #support }
SourcesWriterWaysTest >> saidAboutMoves [
	"What was said, where a row expects nothing: all but that an edit was refused earlier."
	^ (said reject: [ :each | (each includesSubstring: ' was not written') or: [ (each includesSubstring: ' stays in ') or: [ each includesSubstring: 'is in no file' ] ] ]) asArray
]

{ #category : #support }
SourcesWriterWaysTest >> pathOf: aFile of: aClassName [
	"'WayShop.class' of 'WayOrder' is WayShop/WayOrder.class.st."
	| dot |
	dot := aFile indexOf: $..
	^ (aFile copyFrom: 1 to: dot - 1), '/', aClassName, (aFile copyFrom: dot to: aFile size), '.st'
]

{ #category : #support }
SourcesWriterWaysTest >> keysInFiles [
	"'WayOrder>>a' -> the files that have it, 'WayShop.class', of every file that a build reads."
	| found |
	found := Dictionary new.
	files paths do: [ :path | | parts name dot var split |
		parts := (path copyFrom: '/sources/' size + 1 to: path size).
		name := parts copyFrom: (parts indexOf: $/) + 1 to: parts size.
		dot := name indexOf: $..
		(name ~= 'package.st' and: [ (files textAt: '/sources/', (parts copyFrom: 1 to: (parts indexOf: $/)), 'package.st') notNil ]) ifTrue: [
			split := writer chunksOf: ((files textAt: path) utf8Encoded).
			(split at: 2) do: [ :chunk |
				(found at: (name copyFrom: 1 to: dot - 1), ((chunk at: 4) == #class ifTrue: [ ' class>>' ] ifFalse: [ '>>' ]), (chunk at: 5) ifAbsentPut: [ OrderedCollection new ])
					add: (parts copyFrom: 1 to: (parts indexOf: $/) - 1), (name copyFrom: dot to: name size - 3) ] ] ].
	^ found
]

{ #category : #support }
SourcesWriterWaysTest >> filesWith: aMethod [
	^ (self keysInFiles at: aMethod ifAbsent: [ #() ]) asArray sorted
]

{ #category : #support }
SourcesWriterWaysTest >> methodsInTwoFiles [
	| found |
	found := self keysInFiles.
	^ ((found keys select: [ :each | (found at: each) size > 1 ]) collect: [ :each | { each. (found at: each) asArray } ]) asArray
]

{ #category : #support }
SourcesWriterWaysTest >> classNameOf: aMethod [
	^ aMethod copyFrom: 1 to: (aMethod indexOf: ((aMethod includes: Character space) ifTrue: [ Character space ] ifFalse: [ $> ])) - 1
]

{ #category : #support }
SourcesWriterWaysTest >> sideOf: aMethod [
	^ (aMethod includes: Character space) ifTrue: [ #class ] ifFalse: [ #instance ]
]

{ #category : #support }
SourcesWriterWaysTest >> selectorOf: aMethod [
	^ (aMethod copyFrom: (aMethod indexOf: $>) + 2 to: aMethod size) asSymbol
]

{ #category : #support }
SourcesWriterWaysTest >> behaviorOf: aMethod [
	| class |
	class := Smalltalk at: (self classNameOf: aMethod) asSymbol.
	^ (self sideOf: aMethod) == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ]
]

{ #category : #support }
SourcesWriterWaysTest >> methodOf: aMethod [
	^ Behavior methodOf: (self behaviorOf: aMethod) at: (self selectorOf: aMethod)
]

{ #category : #support }
SourcesWriterWaysTest >> sourceOf: aMethod [
	^ (self selectorOf: aMethod) asString, '
	^ 1'
]

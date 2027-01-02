"The MCP endpoint's tool table, toolset 2 (ADR-035 E.1, E.2, E.10; slice WS-MC1a): one row per tool, each a ToolSession operation or two renamed to the tool's schema, or the endpoint's own. A new operation of the browser becomes a tool by one row here and one method of McpEndpoint, so the browser and an agent never disagree on what an operation does.

A row (rows) is { name. title. kind. hints. profile. handler. description. properties. required }: the tool's name (snake_case, MCP's character set), its title; kind #endpoint (answered by McpEndpoint itself: the workspaces, the transcript, image_info), #session (answered by the endpoint's own ToolSession, which evaluates nothing: browsing, the code changes, the diagnostics) or #workspace (answered by the durable session of the workspace its handle names: evaluate, answer_evaluation, inspect, release, run_tests); hints, the annotations stated true among #readOnly, #destructive and #idempotent — every tool states all four, openWorldHint false: the image reaches nothing beyond the host's grants (D.6); profile #read when the read-only profile lists the tool (D.5: browsing, the transcript, image_info, the diagnostics), #all otherwise; handler, the McpEndpoint selector that answers a call; the description the model reads; the properties, each { name. type. description } with type #string, #integer, #boolean, #integers, #strings, #integersOrNulls, #stringsOrNulls, #methods or an Array of the strings an enum allows; and the names required. Tools are listed in this order, which never depends on anything but the release (E.10: deterministic). toolset is 2 since slice WS-MV3 (below): a tool or an optional argument added keeps it; a tool removed or renamed, an argument made required or a result's shape changed increments it, with a CHANGELOG line.

Slice WS-MC2 added run_tests (#workspace: test.run in the workspace's evaluator, ADR-035 E.3), with no hint true — it may change the image, and runs again —, to toolset 1 (a tool added keeps it); slice WS-RJ1 adds recovery's four (ADR-035 J.4, J.5, J.7; #endpoint, toolset 1 kept): checkpoint, an end intent that closes the unit at the next quiet point, idempotent, answering no content (J.5: a hook's answer adds nothing to the context), whose backgroundTasks takes a count, a list or a JSON text (type #tasks), listed in the read-only profile too — it writes the journal, never code —, so that the plugin's hooks reach it there; replay_entry and replay_unit, which apply what a recovery offered, each checked against its target; and rewind_image, which rebuilds the image from a unit's files and restarts it.

Toolset 2 (slice WS-MV3; ADR-035 K.4, the administrator's decision D140): every write — save_method, remove_method, remove_protocol, define_class, remove_class, define_package, remove_package — takes workspace and base, required (K.4 item 3): the token method_source, describe_class or list_packages answers, absent for a new target; save_method's epoch and remove_protocol's selectors give way to base and bases (type #bases: an object of selector to base), and a define_class method item carries its base (#methods); every reply naming a workspace heads its notices (K.4 item 1) where toolset 1 reported changesElsewhere. New tools: watch and unwatch (K.2's explicit half; type #items: an array of { class, side?, selector? } or { package }), watch_changes (the watch task, K.4 item 5) and notices (the UserPromptSubmit hook's, item 7; in the read-only profile); open_workspace takes client (item 4) and checkpoint accept again, which asks the user (item 6).

Slice WS-MV5 (ADR-035 K.8; the administrator's decision D140, K7 (a)) adds adopt_changes (#endpoint, toolset 2 kept: a tool added): take what changed on disk into the image on the user's approval by elicitation, held by the notice gate as a code change.

Slice WS-K42 (ADR-035 K.4 item 3) lets define_package take the base list_packages answered, which redefines the package — its requirements and comment, an argument left out keeping the record's —: an argument's meaning added, toolset 2 kept.

Slice WS-K43 (ADR-021 C.5, C.6; section 28.6.2) words two descriptions anew, no schema changed (toolset 2 kept): class_references answers apart, under retired, the methods still compiled against a removed class of the name, and remove_class's reply counts the methods that still refer to the removed class.

An evaluation that waits at its error (the administrator's decisions D243 and D267): evaluate takes waitAtError, and answer_evaluation (#workspace) says how the evaluation goes on, toolset 2 kept: an optional argument and a tool added.

list_packages and list_classes answer a page (2027-01-02), as implementors does: two optional arguments, from and limit, toolset 2 kept. A program of 5,000 classes in one package got 805,000 characters."
Class {
	#name : #McpTools,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpTools class >> toolset [
	"The tool set's own version (ADR-035 E.10): 2 since slice WS-MV3 (K.4 item 3: workspace and base made required on the writes, epoch and selectors replaced by base and bases, changesElsewhere by the notices)."
	^ 2
]

{ #category : #constants }
McpTools class >> diagnosticViews [
	"The views the diagnostics tool reads (ADR-035 E.2), each a ToolSession operation: section 31's observations, labelled so."
	^ #('processes' 'workers' 'actors' 'waitChains' 'attempts' 'levelZero' 'grants' 'collections' 'system' 'regions' 'sessionActors' 'evaluations')
]

{ #category : #constants }
McpTools class >> operationOfView: aView [
	"The ToolSession operation of a diagnostics view, or nil."
	| index |
	index := self diagnosticViews indexOf: aView.
	index = 0 ifTrue: [ ^ nil ].
	^ #('diag.processes' 'diag.workers' 'diag.actors' 'diag.waitChains' 'diag.attempts' 'diag.levelZero' 'diag.grants' 'diag.collections' 'diag.system' 'lifecycle.regions' 'lifecycle.actors' 'server.evaluations') at: index
]

{ #category : #table }
McpTools class >> rows [
	"Every tool of the toolset, in the order tools/list answers them."
	| workspace optionalWorkspace writingWorkspace side |
	workspace := #('workspace' #string 'The workspace handle open_workspace answered. Its notices — other writers'' changes to code it read or watches — head the reply.').
	optionalWorkspace := #('workspace' #string 'Optional, but pass it: the workspace handle, so that what this call reads is registered and the workspace is told when another writer changes it (its notices head every reply naming it).').
	writingWorkspace := #('workspace' #string 'The workspace handle: a write is held while the workspace has notices not yet delivered, and its notices head the reply.').
	side := { 'side'. #('instance' 'class'). 'instance for the class''s own methods, class for its class side.' }.
	^ {
		{ 'image_info'. 'Image information'. #endpoint. #(#readOnly #idempotent). #read. #imageInfo:.
			'What this image is: the ManyTalk release, the executor, the project and its application packages, the write grant and whose it is (under the read-only profile the browser tabs'' alone), the changes made by evaluation that no file holds, the open workspaces with their notices, whether the watch task is on, the change journal with the last units closed (each with its label and time), the toolset and the protocol revision. Call it first.'.
			#(). #() }.
		{ 'open_workspace'. 'Open a workspace'. #endpoint. #(). #all. #openWorkspace:.
			'Open a workspace: a session of its own that evaluates and holds the objects its evaluations answered, and that is told of other writers'' changes to what it reads. Answers the handle every evaluating, reading and writing tool takes. At most 8 are open; one idle for an hour is closed. Close it when done.'.
			#(#('name' #string 'Optional: a name shown in the Processes view and image_info.') #('client' #string 'Optional: the Claude Code session that opens it (the workflow skill passes its session id), so that the plugin''s prompt hook counts this workspace''s notices for that session.')). #() }.
		{ 'close_workspace'. 'Close a workspace'. #endpoint. #(#destructive #idempotent). #all. #closeWorkspace:.
			'Close a workspace: its running evaluation is cancelled and its inspected objects released; its handle answers closed afterwards.'.
			{ workspace }. #('workspace') }.
		{ 'evaluate'. 'Evaluate Smalltalk'. #workspace. #(#destructive). #all. #evaluate:.
			'Evaluate a Smalltalk expression in a workspace and answer its print string (cut at 10 000 characters), its class and a handle for a value with state, with the compiler''s warnings and the transcript written meanwhile; a failure answers its text and logical stack, or with waitAtError waits until answer_evaluation says how it goes on. With arguments the source is a block, [:shape | shape area], valued with the objects of those handles. Each evaluation is one turn of the workspace''s evaluator actor: an owner-bound object an earlier evaluation made (a Task, a Future, an ActorControl) is refused in a later one with OwnershipError, and a request to Actor current — the evaluator itself — waits until the limit. Held while the workspace has notices not yet delivered. Never change code here: use the code tools, whose changes are written to the files.'.
			{ workspace. #('source' #string 'The Smalltalk expression, or with arguments a block taking them.'). #('arguments' #integers 'Optional: handles of this workspace''s objects, the block''s arguments.'). #('waitAtError' #boolean 'Optional, false by default: true lets the evaluation wait at an error that leaves a choice instead of ending with it. The reply then has waiting, and answer_evaluation says how it goes on. Only when the work so far is worth keeping: until somebody answers, 600 seconds at most by default, this workspace evaluates nothing else, and what the evaluation has borrowed stays borrowed.'). #('timeoutSeconds' #integer 'Optional: the limit, 60 seconds by default; the evaluation is cancelled when it passes.') }.
			#('workspace' 'source') }.
		{ 'answer_evaluation'. 'Answer a waiting evaluation'. #workspace. #(#destructive). #all. #answerEvaluation:.
			'Say how an evaluation goes on that waits at its error: evaluate with waitAtError true answered waiting { number, text, stack, restarts, resumable, sendAgain, borrows, secondsLeft }, and the evaluation stands at the error with nothing unwound. choice is restart (run the restart named restart, one of waiting''s restarts, with parameterCount arguments), value (only if resumable: one argument takes the place of what failed), sendAgain (only if sendAgain: the message is sent once more; save the missing method first, with save_method) or giveUp (the evaluation ends with its error, as without waitAtError). An argument is the literal of a number or a String in sources, or an object of this workspace in handles; nothing is evaluated. Answers as evaluate does: the value, the failure, or waiting again under a new number. A choice that does not fit is refused, and the evaluation waits on. It gives up by itself when secondsLeft have passed; a choice after that is evaluationNotWaiting. Until then evaluate, inspect, release and run_tests of this workspace are refused evaluationWaiting, while the browsing and code tools work. Held while the workspace has notices not yet delivered, except giveUp.'.
			{ workspace. #('number' #integer 'The number waiting has.'). #('choice' #('restart' 'value' 'sendAgain' 'giveUp') 'How the evaluation goes on.'). #('restart' #string 'With the choice restart: the restart''s name, as waiting lists it.'). #('sources' #stringsOrNulls 'Optional: the arguments as literals, each a number or a String as Smalltalk writes it: 42, -1.5, ''a text''. A name or an expression is refused. null where handles has the argument.'). #('handles' #integersOrNulls 'Optional: the arguments as handles of this workspace''s objects, null where sources has the argument.'). #('timeoutSeconds' #integer 'Optional: the limit of what runs after the choice, 60 seconds by default; the evaluation is cancelled when it passes.') }.
			#('workspace' 'number' 'choice') }.
		{ 'inspect'. 'Inspect an object'. #workspace. #(#readOnly #idempotent). #all. #inspect:.
			'Inspect an object a workspace holds: its class, kind, hashes and descriptor, its fields with handles, a page of its indexed elements and its owner (a diagnostic).'.
			{ workspace. #('handle' #integer 'The object''s handle, from evaluate or an earlier inspect.'). #('from' #integer 'Optional: the first indexed element, 1 by default.'). #('limit' #integer 'Optional: how many elements, 64 by default, at most 256.') }.
			#('workspace' 'handle') }.
		{ 'release'. 'Release handles'. #workspace. #(#idempotent). #all. #release:.
			'Release objects a workspace holds; their handles answer notFound afterwards. A workspace keeps 64 objects at most, the oldest released first.'.
			{ workspace. #('handles' #integers 'The handles to release.') }.
			#('workspace' 'handles') }.
		{ 'transcript'. 'Read the transcript'. #endpoint. #(#readOnly #idempotent). #read. #transcript:.
			'A page of the image''s Transcript output after a cursor, from any process: at most 10 000 characters, the next cursor and whether more follows.'.
			#(#('since' #integer 'Optional: the cursor a previous call answered; 0 or absent for all that is kept.')). #() }.
		{ 'list_packages'. 'List packages'. #session. #(#readOnly #idempotent). #read. #listPackages:.
			'The packages of the image with their class counts, each the application''s or the kernel''s, with its base, which remove_package takes back; a page at a time: next, where more follow, is the from of the next one.'.
			{ #('from' #integer 'Optional: the first, 1 by default.'). #('limit' #integer 'Optional: how many, 100 by default; a page is cut where a reply would be too long.'). optionalWorkspace }. #() }.
		{ 'list_classes'. 'List classes'. #session. #(#readOnly #idempotent). #read. #listClasses:.
			'The classes of a package with their superclass, the superclass''s package, kind, version and whether retired, a page at a time: next, where more follow, is the from of the next one.'.
			{ #('package' #string 'The package name.'). #('from' #integer 'Optional: the first, 1 by default.'). #('limit' #integer 'Optional: how many, 100 by default; a page is cut where a reply would be too long.'). optionalWorkspace }. #('package') }.
		{ 'find_class'. 'Find a class'. #session. #(#readOnly #idempotent). #read. #findClass:.
			'Classes whose name matches a pattern: exactly, as a prefix, by its capitals (OC finds OrderedCollection) or as a substring, with their packages.'.
			{ #('pattern' #string 'The pattern.'). #('limit' #integer 'Optional: at most this many, 50 by default.'). optionalWorkspace }. #('pattern') }.
		{ 'describe_class'. 'Describe a class'. #session. #(#readOnly #idempotent). #read. #describeClass:.
			'A class''s Tonel header, comment, kind, descriptor or schema, its protocols with their selectors on both sides, and its base, which define_class of it and remove_class take back. With workspace, the class is registered.'.
			{ #('class' #string 'The class name.'). #('identityHash' #integer 'Optional: a retired version''s identity hash, as list_classes answers it.'). optionalWorkspace }. #('class') }.
		{ 'method_source'. 'Read a method'. #session. #(#readOnly #idempotent). #read. #methodSource:.
			'A method''s source, category, primitive and pragmas, and its base, which save_method and remove_method take back. With workspace, the method is registered: another writer''s change of it comes as a notice.'.
			{ #('class' #string 'The class name.'). side. #('selector' #string 'The selector.'). optionalWorkspace }. #('class' 'side' 'selector') }.
		{ 'implementors'. 'Implementors'. #session. #(#readOnly #idempotent). #read. #implementors:.
			'The classes that define a selector, a page at a time.'.
			{ #('selector' #string 'The selector.'). #('from' #integer 'Optional: the first, 1 by default.'). #('limit' #integer 'Optional: how many, 100 by default.'). optionalWorkspace }. #('selector') }.
		{ 'senders'. 'Senders'. #session. #(#readOnly #idempotent). #read. #senders:.
			'The methods that send a selector (by their literals: special and inlined selectors are named so), a page at a time.'.
			{ #('selector' #string 'The selector.'). #('from' #integer 'Optional: the first, 1 by default.'). #('limit' #integer 'Optional: how many, 100 by default.'). optionalWorkspace }. #('selector') }.
		{ 'class_references'. 'Class references'. #session. #(#readOnly #idempotent). #read. #classReferences:.
			'The methods that refer to a class, a page at a time; apart, under retired, the methods still compiled against a removed class of that name, which saving them again with their source rebinds.'.
			{ #('class' #string 'The class name.'). #('from' #integer 'Optional: the first, 1 by default.'). #('limit' #integer 'Optional: how many, 100 by default.'). optionalWorkspace }. #('class') }.
		{ 'export_tonel'. 'Export Tonel'. #session. #(#readOnly #idempotent). #read. #exportTonel:.
			'The Tonel text of a class or of a package, as its files hold it. One of more than 190 000 characters is refused (tooLong) and says where to read it: in the project''s files, or class by class.'.
			{ #('class' #string 'A class name (or package).'). #('package' #string 'A package name (or class).'). optionalWorkspace }. #() }.
		{ 'classify_class'. 'Classify a class header'. #session. #(#readOnly #idempotent). #read. #classifyClass:.
			'The dry run of a class header edit: whether it changes nothing (noChange), is ordinary, changes the instance variables of the class and of the objects that exist (layoutChanging, with objects, about how many), changes the descriptor (a new version) or is refused, with the deciding properties and, as reason, what to write instead. For other instance variables changes says what becomes of each: removed, with how many objects have a value in it, which goes too; users, the methods that use one of them and have to come along corrected; renamed and methods, which get the new name by themselves; open, where nobody has said yet whether a new one is an old one under another name. Ask the user before values go. Changes nothing. Where instance variables change it counts the objects in a short stop of the image.'.
			{ #('definition' #string 'The Tonel class header.'). #('package' #string 'Optional: the package the class would be in.'). #('class' #string 'Optional: the class the header edits.'). #('renamed' #names 'Optional: the instance variables that only get another name, as define_class takes them.'). optionalWorkspace }. #('definition') }.
		{ 'save_method'. 'Save a method'. #session. #(#destructive #idempotent). #all. #saveMethod:.
			'Compile and install a method and write it to the project''s files. base is the base method_source answered, or the string "absent" for a new method (never left out): a method changed since is refused as stale, never replaced unseen, and one another writer changed last is replaced only when the user approves it in a dialog the image shows (never on your word). Under a project a kernel method is never saved over; add a selector of your own under an extension category of an application package (*Package). Answers the method''s new base.'.
			{ writingWorkspace. #('class' #string 'The class name.'). side. #('source' #string 'The method''s source.'). #('category' #string 'Optional: the protocol.'). #('base' #string 'The base method_source answered, or the string "absent" for a new method.') }. #('workspace' 'class' 'side' 'source' 'base') }.
		{ 'remove_method'. 'Remove a method'. #session. #(#destructive #idempotent). #all. #removeMethod:.
			'Remove a method and rewrite its files. base is the base method_source answered; another writer''s version is removed only on the user''s approval.'.
			{ writingWorkspace. #('class' #string 'The class name.'). side. #('selector' #string 'The selector.'). #('base' #string 'The base method_source answered.') }. #('workspace' 'class' 'side' 'selector' 'base') }.
		{ 'remove_protocol'. 'Remove a protocol'. #session. #(#destructive #idempotent). #all. #removeProtocol:.
			'Remove every method of a protocol and rewrite the files. bases names each method of the protocol with the base method_source answered: another set of methods, or one changed since, is refused as stale.'.
			{ writingWorkspace. #('class' #string 'The class name.'). side. #('protocol' #string 'The protocol.'). #('bases' #bases 'Each method of the protocol, its selector to its base.') }. #('workspace' 'class' 'side' 'protocol' 'bases') }.
		{ 'define_class'. 'Define a class'. #session. #(#destructive). #all. #defineClass:.
			'Define a class from its Tonel header with its methods, change a header in place, or make a new version; the files are written. Other instance variables reach every object that exists at once: a new one holds nil, one that is gone takes its values along, and the values of the others stay, in whatever order. A variable that goes while another comes may be the same under another name: renamed says so, its values stay, and its new name comes into the methods that use it by itself. The methods that use a variable which goes come along corrected, those of classes below too; the refusal without them has their sources and bases. Where objects have values in a variable that goes, on a class of your own too, removed says that you know how many (refused before, with the number), and then the user is asked in a dialog with the number of now; only their yes lets the values go. All of it or nothing, in one stop as long as a collection of the whole memory; report in the answer says what has happened, to how many objects. base is the class''s base describe_class answered, or the string "absent" for a new class (never left out); a method of methods that exists carries the base method_source answered, a new one none. Answers the class''s new base.'.
			{ writingWorkspace. #('package' #string 'The package.'). #('definition' #string 'The Tonel class header.'). #('base' #string 'The base describe_class answered, or the string "absent" for a new class.'). #('comment' #string 'Optional: the class comment.'). #('newVersion' #boolean 'Optional: true for a new version of an existing class, whose objects keep the old one.'). #('methods' #methods 'Optional: the methods of a new class, a new version or other instance variables (any other header change takes none: save_method), each { class, side, source, category, base }: class for a method of a class below the changed one, base for a method that exists.'). #('renamed' #names 'Optional: the instance variables that only get another name, { "old": "new" }, whose contents stay; {} says that none does. Needed where one goes and another comes.'). #('removed' #counts 'Optional: the instance variables that go with values in them, { "name": 412 }, each with the number of objects that classify_class or a refusal said. It is no permission: the user is asked.') }. #('workspace' 'package' 'definition' 'base') }.
		{ 'remove_class'. 'Remove a class'. #session. #(#destructive #idempotent). #all. #removeClass:.
			'Remove a class; the reply names its file to delete by hand and how many methods still refer to the removed class. base is the base describe_class answered.'.
			{ writingWorkspace. #('class' #string 'The class name.'). #('base' #string 'The base describe_class answered.') }. #('workspace' 'class' 'base') }.
		{ 'define_package'. 'Define a package'. #session. #(#destructive). #all. #definePackage:.
			'Define a package, or redefine one that exists, and write its package.st. base is the string "absent" for a new package (never left out), or the base list_packages answered for one that exists, whose requirements and comment the call replaces, an argument left out keeping the package''s own: a package changed since is refused as stale, and one another writer changed last is replaced only when the user approves it. Under a project a kernel package is never redefined. Answers the package''s new base.'.
			{ writingWorkspace. #('name' #string 'The package name.'). #('base' #string 'The string "absent" for a new package, or the base list_packages answered.'). #('requires' #strings 'Optional: the packages it requires; left out, a redefinition keeps them.'). #('comment' #string 'Optional: the package comment; left out, a redefinition keeps it, null removes it.') }. #('workspace' 'name' 'base') }.
		{ 'remove_package'. 'Remove a package'. #session. #(#destructive). #all. #removePackage:.
			'Remove a package without classes; the reply names its directory to delete by hand. base is the base list_packages answered.'.
			{ writingWorkspace. #('name' #string 'The package name.'). #('base' #string 'The base list_packages answered.') }. #('workspace' 'name' 'base') }.
		{ 'run_tests'. 'Run tests'. #workspace. #(). #all. #runTests:.
			'Run SUnit tests in this live image, in a workspace: by default the tests of the application''s packages; package or class names others (a kernel package''s too), selector narrows them to one test method, kernel true adds every kernel test. Each test runs isolated under a time limit and is reported passed, failed, error or skipped, a failure with its message and stack. The quick check: the image keeps what the tests change, and manytalk test --project proves the files. Many kernel tests need manytalk test''s fresh process: their failures here are expected.'.
			{ workspace. #('package' #string 'Optional: a package whose test classes run.'). #('class' #string 'Optional: one test class.'). #('selector' #string 'Optional: only the tests with this selector.'). #('kernel' #boolean 'Optional: true to add the kernel''s tests to the application''s.'). #('timeoutSeconds' #integer 'Optional: the limit of each test, 10 seconds by default; a test past it is cancelled and reported as an error.') }.
			#('workspace') }.
		{ 'diagnostics'. 'Diagnostics'. #session. #(#readOnly #idempotent). #read. #diagnostics:.
			'One diagnostic view: implementation observations (section 31) that decide nothing: processes, workers, actors, waitChains, attempts, levelZero, grants, collections, system, regions, sessionActors, evaluations.'.
			{ { 'view'. self diagnosticViews. 'The view.' }. #('limit' #integer 'Optional: at most this many records, for actors, waitChains, grants and attempts.'). optionalWorkspace }. #('view') }.
		{ 'cancel_evaluation'. 'Cancel an evaluation'. #session. #(#idempotent). #all. #cancelEvaluation:.
			'Cancel the evaluation that runs in a process, as the evaluations view lists it: a workspace''s or a browser tab''s. The session goes on.'.
			#(#('pid' #integer 'The pid of the process running the evaluation.')). #('pid') }.
		{ 'collect_garbage'. 'Collect garbage'. #session. #(#idempotent). #all. #collectGarbage:.
			'Run one collection and answer its pause and the heap before and after.'.
			#(#('compacting' #boolean 'Optional: true for a compacting collection.')). #() }.
		{ 'checkpoint'. 'Checkpoint'. #endpoint. #(). #read. #checkpoint:.
			'Mark the end of a piece of work: the image closes its unit at the next moment no call is in flight, with a snapshot of the project''s files that recovery and rewind_image go back to. Call it when a task is done. With backgroundTasks (a count, the list or its JSON text) work still running in the background holds the close until a later checkpoint without it. Answers no content.'.
			#(#('backgroundTasks' #tasks 'Optional: the background tasks still running, a count, their list or a JSON text of either; any holds the close.') #('intent' #('checkpoint' 'stop' 'prompt') 'Optional: what calls: checkpoint (a skill, the default), stop or prompt (the plugin''s hooks).') #('label' #string 'Optional: a label for the eye, kept with the unit this checkpoint closes (one closes even when nothing changed since the last); its first line is kept, cut at 80 characters.') #('accept' #boolean 'Optional: true asks the user, in a dialog the image shows, whether the unit may close with the project''s files as they are while they differ from the image; only the user''s answer accepts them, never this argument.')). #() }.
		{ 'replay_entry'. 'Replay an offered entry'. #endpoint. #(#destructive). #all. #replayEntry:.
			'Apply one entry a recovery offered (image_info lists them under recovery, by seq): a code change through the package manager, written to the files, only if its target is as the entry found it — else refused, naming then and now; a method an evaluation installed, installed again, unwritten; an evaluation is answered with its source and never run again by itself: evaluate it again if it is needed.'.
			{ #('seq' #integer 'The entry''s seq, as the recovery lists it.'). optionalWorkspace }. #('seq') }.
		{ 'replay_unit'. 'Replay an offered unit'. #endpoint. #(#destructive). #all. #replayUnit:.
			'Apply every entry a recovery offered of one unit, in their order, each checked as replay_entry checks it; a refused one does not stop the others. Undoes a rewind_image that went too far.'.
			{ #('unit' #integer 'The unit, as the recovery lists its entries.'). optionalWorkspace }. #('unit') }.
		{ 'rewind_image'. 'Rewind the image'. #endpoint. #(#destructive). #all. #rewindImage:.
			'Rebuild the image from the project''s files as they were at a unit''s close: by default the unit the files now match (after Claude Code''s rewind or a git checkout), else the last closed unit. The image''s own writes after the unit are taken back, hand edits kept unless force (kept in the journal''s store either way), the methods evaluations installed are installed again, and every change after the unit is offered for replay_entry and replay_unit. Where somebody else has changed code since that unit, a tab of the browser or another session, or has evaluated anything in a tab, or where a program in the image listens on a port, the user is asked first in a dialog that says what goes; force doesn''t answer for them. Every workspace closes; the image restarts and answers with the report.'.
			#(#('unit' #integer 'Optional: the unit to rebuild from; image_info''s journal lists the last ones with their labels and times.') #('force' #boolean 'Optional: true to restore files edited by hand too.')). #() }.
		{ 'watch'. 'Watch code'. #endpoint. #(#idempotent). #all. #watchTool:.
			'Register methods, classes or packages you took into account without reading them through a tool (code seen in a test''s failure, a class an evaluation used): another writer''s change of them comes as a notice heading the workspace''s next reply. Reads register by themselves. Without items, the workspace''s registrations counted by kind.'.
			{ workspace. #('items' #items 'Optional: each { class, side?, selector? } a method, { class } a whole class, { package } a whole package.') }. #('workspace') }.
		{ 'unwatch'. 'Stop watching code'. #endpoint. #(#idempotent). #all. #unwatchTool:.
			'Drop registrations of a workspace — what you read or watched and no longer build on — so that changes of it no longer come as notices; all drops every one.'.
			{ workspace. #('items' #items 'Optional: each { class, side?, selector? }, { class } or { package }.'). #('all' #boolean 'Optional: true drops every registration of the workspace.') }. #('workspace') }.
		{ 'watch_changes'. 'Watch for changes'. #endpoint. #(#readOnly #idempotent). #all. #watchChanges:.
			'Where the image''s watch is on and the client runs MCP tasks: a task that completes once another writer changed code the workspace depends on, or empty after ten minutes; its result names the changes, which still head the next reply. On a result that wakes you: tell the user what changed and ask what to do, never act on it unasked. Otherwise it answers at once with the notices pending.'.
			{ workspace }. #('workspace') }.
		{ 'adopt_changes'. 'Take in files changed on disk'. #endpoint. #(#destructive). #all. #adoptChanges:.
			'Take into the image what changed on disk in the project''s files since the image read or wrote them — a hand edit, a checkout, your own Edit of a Tonel file, another process —, which notices name (changed on disk) and image_info lists under diverged; a notice marked returned (returned on disk) says a file is back to what the image last read or wrote, with nothing to take in. A file that does not read as Tonel (a notice marked unread) is never offered: fix it, or restart from the files. The user is asked in a dialog the image shows, with each change''s difference; only on their yes is anything taken in, through the package manager, writing nothing but a variable''s new name into the methods that use it; a package.st''s requirements and comment are taken as define_package''s redefinition would take them, or left as they are, and said so, where they name an unknown package or make a cycle. A target changed both on disk and in the image takes the file''s version unless keep names its key (as diverged lists it: Shape >> area, class Shape), whose image version is then written over the file. Until a file is taken in, a write of its targets is refused conflict. A class header that leaves out an instance variable in which objects have a value, or has a new one where another is missing, is refused with all the files as long as removed doesn''t say that you know the number, or renamed what the user wants: the refusal has the numbers and the words to send. The dialog has the number of now, and if there are more objects by the user''s yes, it asks again. Without paths every file that differs. Held while the workspace has notices not yet delivered.'.
			{ writingWorkspace. #('paths' #strings 'Optional: the files, relative to the sources root (Shapes/Shape.class.st); every file that differs by default.'). #('keep' #strings 'Optional: the keys of targets changed in both whose image version stays and is written over the file.'). #('renamed' #namesByClass 'Optional: by class, the instance variables that only have another name in the file, { "Account": { "old": "new" } }, whose values stay; {} for a class says that none does.'). #('removed' #countsByClass 'Optional: by class, the instance variables that go with values in them, { "Account": { "name": 412 } }, each with the number of objects that the refusal said. It is no permission: the dialog asks the user.') }. #('workspace') }.
		{ 'notices'. 'Count notices'. #endpoint. #(#readOnly #idempotent). #read. #noticesTool:.
			'For the plugin''s prompt hook: how many changes by other writers the workspaces a Claude Code session opened have not yet been told of, as the hook''s JSON output (counts and workspace numbers, no text); {} when none. Delivers nothing: call a tool naming the workspace to read them.'.
			#(#('client' #string 'The Claude Code session id the workspaces were opened with.')). #('client') }
	}
]

{ #category : #table }
McpTools class >> rowNamed: aName [
	"The row of the tool aName, or nil."
	^ self rows detect: [ :each | (each at: 1) = aName ] ifNone: [ nil ]
]

{ #category : #table }
McpTools class >> rowsFor: aProfile [
	"The rows the profile lists: every row under #all, the reading ones under #read (ADR-035 D.5)."
	aProfile == #read ifFalse: [ ^ self rows ].
	^ self rows select: [ :each | (each at: 5) == #read ]
]

{ #category : #rendering }
McpTools class >> definitionOf: aRow [
	"The tool definition tools/list answers for aRow: name, title, description, inputSchema (JSON Schema 2020-12, no further properties), annotations with every hint stated, and for export_tonel the _meta key Claude Code reads to keep a package's text inline (E.6)."
	| hints definition |
	hints := aRow at: 4.
	definition := Dictionary new
		at: 'name' put: (aRow at: 1);
		at: 'title' put: (aRow at: 2);
		at: 'description' put: (aRow at: 7);
		at: 'inputSchema' put: (self schemaOf: (aRow at: 8) required: (aRow at: 9));
		at: 'annotations' put: (Dictionary new
			at: 'title' put: (aRow at: 2);
			at: 'readOnlyHint' put: (hints includes: #readOnly);
			at: 'destructiveHint' put: (hints includes: #destructive);
			at: 'idempotentHint' put: (hints includes: #idempotent);
			at: 'openWorldHint' put: false;
			yourself);
		yourself.
	(aRow at: 1) = 'export_tonel' ifTrue: [
		definition at: '_meta' put: (Dictionary new at: 'anthropic/maxResultSizeChars' put: 200000; yourself) ].
	^ definition
]

{ #category : #rendering }
McpTools class >> schemaOf: someProperties required: someNames [
	"An object schema of someProperties ({ name. type. description }), someNames required, no other property."
	| properties schema |
	properties := Dictionary new.
	someProperties do: [ :each | properties at: (each at: 1) put: (self schemaOfType: (each at: 2) description: (each at: 3)) ].
	schema := Dictionary new
		at: 'type' put: 'object';
		at: 'properties' put: properties;
		at: 'additionalProperties' put: false;
		yourself.
	someNames isEmpty ifFalse: [ schema at: 'required' put: someNames asArray ].
	^ schema
]

{ #category : #rendering }
McpTools class >> schemaOfType: aType description: aString [
	"The schema of one property."
	| schema |
	schema := Dictionary new.
	aType isArray
		ifTrue: [ schema at: 'type' put: 'string'; at: 'enum' put: aType ]
		ifFalse: [
			aType == #string ifTrue: [ schema at: 'type' put: 'string' ].
			aType == #integer ifTrue: [ schema at: 'type' put: 'integer' ].
			aType == #tasks ifTrue: [ schema at: 'type' put: #('integer' 'array' 'string') ].
			(aType == #bases or: [ aType == #names ]) ifTrue: [ schema at: 'type' put: 'object'; at: 'additionalProperties' put: (Dictionary new at: 'type' put: 'string'; yourself) ].
			aType == #items ifTrue: [
				schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new
					at: 'type' put: 'object';
					at: 'properties' put: (Dictionary new
						at: 'class' put: (Dictionary new at: 'type' put: 'string'; yourself);
						at: 'side' put: (Dictionary new at: 'type' put: 'string'; at: 'enum' put: #('instance' 'class'); yourself);
						at: 'selector' put: (Dictionary new at: 'type' put: 'string'; yourself);
						at: 'package' put: (Dictionary new at: 'type' put: 'string'; yourself);
						yourself);
					yourself) ].
			aType == #counts ifTrue: [ schema at: 'type' put: 'object'; at: 'additionalProperties' put: (Dictionary new at: 'type' put: 'integer'; yourself) ].
			(aType == #namesByClass or: [ aType == #countsByClass ]) ifTrue: [
				schema at: 'type' put: 'object'; at: 'additionalProperties' put: (Dictionary new
					at: 'type' put: 'object';
					at: 'additionalProperties' put: (Dictionary new at: 'type' put: (aType == #namesByClass ifTrue: [ 'string' ] ifFalse: [ 'integer' ]); yourself);
					yourself) ].
			aType == #boolean ifTrue: [ schema at: 'type' put: 'boolean' ].
			aType == #integers ifTrue: [ schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new at: 'type' put: 'integer'; yourself) ].
			aType == #strings ifTrue: [ schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new at: 'type' put: 'string'; yourself) ].
			aType == #integersOrNulls ifTrue: [ schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new at: 'type' put: #('integer' 'null'); yourself) ].
			aType == #stringsOrNulls ifTrue: [ schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new at: 'type' put: #('string' 'null'); yourself) ].
			aType == #methods ifTrue: [
				schema at: 'type' put: 'array'; at: 'items' put: (Dictionary new
					at: 'type' put: 'object';
					at: 'properties' put: (Dictionary new
						at: 'class' put: (Dictionary new at: 'type' put: 'string'; yourself);
						at: 'side' put: (Dictionary new at: 'type' put: 'string'; at: 'enum' put: #('instance' 'class'); yourself);
						at: 'source' put: (Dictionary new at: 'type' put: 'string'; yourself);
						at: 'category' put: (Dictionary new at: 'type' put: 'string'; yourself);
						at: 'base' put: (Dictionary new at: 'type' put: 'string'; yourself);
						yourself);
					at: 'required' put: #('source');
					at: 'additionalProperties' put: false;
					yourself) ] ].
	schema at: 'description' put: aString.
	^ schema
]

{ #category : #checking }
McpTools class >> problemOf: someArguments for: aRow [
	"Why someArguments, a call's arguments object, do not fit aRow's schema — a required property missing, an unknown one, a value of another type —, or nil: the tool execution error the model corrects itself from (MCP's input validation errors are tool results, isError true)."
	| properties |
	properties := aRow at: 8.
	(aRow at: 9) do: [ :name |
		(someArguments includesKey: name) ifFalse: [
			name = 'workspace' ifTrue: [ ^ (aRow at: 1), ' runs in a workspace: open a workspace (open_workspace) and pass its handle as workspace' ].
			name = 'base' ifTrue: [ ^ (aRow at: 1), ' needs the argument base: ', (self baseHintOf: aRow) ].
			^ (aRow at: 1), ' needs the argument ', name ] ].
	someArguments keysAndValuesDo: [ :key :value | | property |
		property := properties detect: [ :each | (each at: 1) = key ] ifNone: [ nil ].
		property isNil ifTrue: [ ^ (aRow at: 1), ' takes no argument ', (key size > self nameLimit ifTrue: [ self inRefusal: key ] ifFalse: [ key printString ]) ].
		(value == nil or: [ self value: value fits: (property at: 2) ]) ifFalse: [
			^ 'the argument ', key, ' of ', (aRow at: 1), ' must be ', (self wordOf: (property at: 2)) ].
		(self sizeOfLongNameIn: value of: key) ifNotNil: [ :size |
			^ 'the argument ', key, ' of ', (aRow at: 1), ' has a name of ', size printString, ' characters: no name is longer than ', self nameLimit printString ] ].
	^ nil
]

{ #category : #checking }
McpTools class >> baseHintOf: aRow [
	"What a write's base is, for the refusal of a call that left it out (slice WS-MC5; 0.7.0's walkthrough, where a session without the plugin's skills read 'absent for a new method' as leave it out): the token the tool's reader answered, or, for a tool that makes its target, the string ""absent""."
	| reader makes |
	reader := (#('save_method' 'remove_method') includes: (aRow at: 1))
		ifTrue: [ 'method_source' ]
		ifFalse: [ (#('define_class' 'remove_class') includes: (aRow at: 1)) ifTrue: [ 'describe_class' ] ifFalse: [ 'list_packages' ] ].
	makes := #('save_method' 'define_class' 'define_package') includes: (aRow at: 1).
	^ 'the base ', reader, ' answered', (makes ifTrue: [ ', or the string "absent" (base: "absent") for a target that does not exist yet' ] ifFalse: [ '' ])
]

{ #category : #checking }
McpTools class >> value: anObject fits: aType [
	"Whether anObject, a parsed JSON value, has the property type aType."
	aType isArray ifTrue: [ ^ aType includes: anObject ].
	aType == #string ifTrue: [ ^ anObject isKindOf: String ].
	aType == #integer ifTrue: [ ^ self isPlainInteger: anObject ].
	aType == #tasks ifTrue: [ ^ (self isPlainInteger: anObject) or: [ anObject isArray or: [ anObject isKindOf: String ] ] ].
	aType == #boolean ifTrue: [ ^ anObject == true or: [ anObject == false ] ].
	aType == #integers ifTrue: [ ^ anObject isArray and: [ anObject allSatisfy: [ :each | self isPlainInteger: each ] ] ].
	aType == #strings ifTrue: [ ^ anObject isArray and: [ anObject allSatisfy: [ :each | each isKindOf: String ] ] ].
	aType == #integersOrNulls ifTrue: [ ^ anObject isArray and: [ anObject allSatisfy: [ :each | each isNil or: [ self isPlainInteger: each ] ] ] ].
	aType == #stringsOrNulls ifTrue: [ ^ anObject isArray and: [ anObject allSatisfy: [ :each | each isNil or: [ each isKindOf: String ] ] ] ].
	aType == #methods ifTrue: [
		^ anObject isArray and: [ anObject allSatisfy: [ :each |
			(each isKindOf: Dictionary) and: [ each keys allSatisfy: [ :key | #('class' 'side' 'source' 'category' 'base') includes: key ] ] ] ] ].
	aType == #items ifTrue: [ ^ anObject isArray and: [ anObject allSatisfy: [ :each | each isKindOf: Dictionary ] ] ].
	aType == #names ifTrue: [ ^ (anObject isKindOf: Dictionary) and: [ anObject values allSatisfy: [ :each | each isKindOf: String ] ] ].
	aType == #counts ifTrue: [ ^ (anObject isKindOf: Dictionary) and: [ anObject values allSatisfy: [ :each | (self isPlainInteger: each) and: [ each >= 0 ] ] ] ].
	aType == #namesByClass ifTrue: [ ^ (anObject isKindOf: Dictionary) and: [ anObject values allSatisfy: [ :each | self value: each fits: #names ] ] ].
	aType == #countsByClass ifTrue: [ ^ (anObject isKindOf: Dictionary) and: [ anObject values allSatisfy: [ :each | self value: each fits: #counts ] ] ].
	aType == #bases ifTrue: [ ^ (anObject isKindOf: Dictionary) and: [ anObject notEmpty and: [ anObject values allSatisfy: [ :each | each isKindOf: String ] ] ] ].
	^ false
]

{ #category : #checking }
McpTools class >> isPlainInteger: anObject [
	"Whether anObject is an Integer of at most 64 bits. No count, handle, sequence number or id needs more, and one that a refusal names is printed."
	^ anObject isInteger and: [ anObject between: -9223372036854775808 and: 9223372036854775807 ]
]

{ #category : #checking }
McpTools class >> nameLimit [
	"The most characters of a name in a tool's arguments: a class, a selector, a package, a path, a handle, a token."
	^ 4096
]

{ #category : #checking }
McpTools class >> inRefusal: aName [
	"aName as a refusal repeats it: itself, or its size when it is longer than any name."
	^ aName size > self nameLimit ifTrue: [ '(a name of ', aName size printString, ' characters)' ] ifFalse: [ aName ]
]

{ #category : #checking }
McpTools class >> sizeOfLongNameIn: aValue of: aKey [
	"The size of the first name in aValue, the argument aKey, that is longer than nameLimit, or nil. Everything is a name but the arguments that hold a text of any length: source text, comments and the background tasks. A longer one names nothing, and a tool that looked for it would search, print and send it in the endpoint's turn."
	(#('source' 'sources' 'definition' 'comment' 'backgroundTasks') includes: aKey) ifTrue: [ ^ nil ].
	(aValue isKindOf: String) ifTrue: [ ^ aValue size > self nameLimit ifTrue: [ aValue size ] ifFalse: [ nil ] ].
	aValue isArray ifTrue: [
		aValue do: [ :each | (self sizeOfLongNameIn: each of: aKey) ifNotNil: [ :size | ^ size ] ].
		^ nil ].
	(aValue isKindOf: Dictionary) ifTrue: [
		aValue keysAndValuesDo: [ :key :each |
			key size > self nameLimit ifTrue: [ ^ key size ].
			(self sizeOfLongNameIn: each of: key) ifNotNil: [ :size | ^ size ] ] ].
	^ nil
]

{ #category : #checking }
McpTools class >> wordOf: aType [
	"The words a type's refusal uses."
	aType isArray ifTrue: [ ^ 'one of ', (aType inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text, ', ', each ] ]) ].
	aType == #integers ifTrue: [ ^ 'an array of integers of at most 64 bits' ].
	aType == #strings ifTrue: [ ^ 'an array of strings' ].
	aType == #integersOrNulls ifTrue: [ ^ 'an array of integers of at most 64 bits, or null' ].
	aType == #stringsOrNulls ifTrue: [ ^ 'an array of strings, or null' ].
	aType == #methods ifTrue: [ ^ 'an array of { class, side, source, category, base } objects, with no other key' ].
	aType == #items ifTrue: [ ^ 'an array of { class, side, selector } or { package } objects' ].
	aType == #names ifTrue: [ ^ 'an object of names, { "old": "new" }' ].
	aType == #counts ifTrue: [ ^ 'an object of numbers, { "name": 12 }' ].
	aType == #namesByClass ifTrue: [ ^ 'an object of names by class, { "Account": { "old": "new" } }' ].
	aType == #countsByClass ifTrue: [ ^ 'an object of numbers by class, { "Account": { "name": 12 } }' ].
	aType == #bases ifTrue: [ ^ 'an object of at least one selector, each its base' ].
	aType == #integer ifTrue: [ ^ 'an integer of at most 64 bits' ].
	aType == #tasks ifTrue: [ ^ 'a count, an array or a JSON text of either' ].
	aType == #boolean ifTrue: [ ^ 'true or false' ].
	^ 'a string'
]

{ #category : #checking }
McpTools class >> isValidName: aString [
	"Whether aString is a tool name as MCP has it: 1 to 128 of A-Z a-z 0-9 _ - . (the tests check every row)."
	(aString isKindOf: String) ifFalse: [ ^ false ].
	(aString size between: 1 and: 128) ifFalse: [ ^ false ].
	^ aString allSatisfy: [ :each | (each codePoint < 128 and: [ each isAlphaNumeric ]) or: [ '_-.' includes: each ] ]
]

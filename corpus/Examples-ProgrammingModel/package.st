"The executable programming-model examples required by spec §33.6, one class per example
(Example07ValueVersions, Example10InvocationPrivateCells, ...): each is a TestCase whose class
comment is the documentation and whose test method is the executable example, carrying the
<conforms: 'E-33.6-nn'> pragma of its matrix row. The examples use the same capture, ownership,
cancellation and reflection rules as application code. Narrative versions live in
docs/programming-model/. Stage 1 delivers examples 7 and 10; the others arrive with the
milestones that bring their facilities (docs/roadmap.md)."
Package { #name : #'Examples-ProgrammingModel', #requires : [ #SUnit ] }

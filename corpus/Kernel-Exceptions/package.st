"Exceptions and handler control (spec §5.1, §5.4, §18, §19.11, §33.3): Exception and its control
protocol (signal, return:, retry, resume:, pass, outer), Error, Notification and Warning, the
kernel error classes including the §4.11.4 ownership-protocol categories, ExceptionSet, the
ExceptionEscapeSchema description, the ExportProjection descriptor (ADR-016 §3), and the
BlockClosure handler methods on:do:, ensure: and ifCurtailed:. Escape schemas are declared in
class headers (#escapeSchema); built-in exceptions declare trusted schemas with typed delivery.
Any class may declare an export projection (#exportProjection), which a schema field of kind
#projection uses; the kernel collections and streams have built-in ones."
Package { #name : #'Kernel-Exceptions', #requires : [ #'Kernel-Closures' ] }

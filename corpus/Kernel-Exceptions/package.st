"Exceptions and handler control (spec §5.1, §5.4, §18, §19.11, §33.3): Exception and its control
protocol (signal, return:, retry, resume:, pass, outer), Error, Notification and Warning, the
kernel error classes including the §4.11.4 ownership-protocol categories, ExceptionSet, the
ExceptionEscapeSchema description, and the BlockClosure handler methods on:do:, ensure: and
ifCurtailed:. Escape schemas are declared in class headers (#escapeSchema); built-in exceptions
declare trusted schemas with typed delivery."
Package { #name : #'Kernel-Exceptions', #requires : [ #'Kernel-Closures' ] }

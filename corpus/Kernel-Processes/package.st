"Logical processes and their execution context (spec §5, §6.3–6.4, §8.11.7, §28.1): Process,
the ProcessorScheduler behind the global Processor (activeProcess, yield, checkCancellation),
logical Contexts (with tempNames, the imported bindings a boundary-invoked activation sees),
dynamic bindings and process-local facilities. Stage 2 adds processes through the concurrency
facilities (Kernel-Concurrency); there is no suspend, resume, fork or terminate protocol
(ADR-009 P9)."
Package { #name : #'Kernel-Processes', #requires : [ #'Kernel-Collections' ], #globals : { #Processor : #ProcessorScheduler } }
